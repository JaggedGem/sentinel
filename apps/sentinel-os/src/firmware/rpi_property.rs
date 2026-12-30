//! Channel 8 carries Arm requests to VideoCore (VC). Each request uses one tag. Buffer
//! lengths on the wire count bytes while the payload arrays count 32-bit words.
//!
//! References
//! - [Property message layout](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#:~:text=Buffer%20contents)
//! - [Tag request and response fields](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#:~:text=Tag%20format)

use sentinel_bitops::{BitField, BitOps};

use crate::{
  drivers::bcm2835_mailbox::{BUFFER_WORDS, Mailbox, MailboxError},
  time::Clock,
};

const RESPONSE_LENGTH: BitField = BitField::new(0, 31);

const CHANNEL: u32 = 8;
const RESPONSE_BIT: u32 = sentinel_bitops::bit_mask!(u32, 31);
const SUCCESS: u32 = RESPONSE_BIT;
const PARSE_ERROR: u32 = RESPONSE_BIT | 1;
const VALUE_OFFSET: usize = 5;
const OVERHEAD_WORDS: usize = VALUE_OFFSET + 1;

#[derive(Debug)]
pub enum PropertyError {
  Mailbox(MailboxError),
  InvalidRequest,
  Rejected,
  InvalidResponse,
  Unsupported,
}

impl core::fmt::Display for PropertyError {
  fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    formatter.write_str(match self {
      Self::Mailbox(error) => match error {
        MailboxError::InvalidMessage => "invalid mailbox message",
        MailboxError::BufferOutsideRam => "mailbox buffer outside VideoCore-accessible RAM",
        MailboxError::WriteTimeout => "mailbox write FIFO timed out",
        MailboxError::ResponseTimeout => "firmware reply timed out",
        MailboxError::PreviousResponsePending => "previous firmware reply still pending",
      },
      Self::InvalidRequest => "invalid property request",
      Self::Rejected => "firmware rejected the property request",
      Self::InvalidResponse => "invalid property response",
      Self::Unsupported => "unsupported by firmware",
    })
  }
}

/// Send one word-oriented property tag. Independent requests let older firmware
/// reject an optional tag while the caller still gets the other measurements.
pub fn request<const N: usize>(
  mailbox: &mut Mailbox,
  clock: &Clock,
  tag: u32,
  input: &[u32],
) -> Result<[u32; N], PropertyError> {
  let value_words = N.max(input.len());
  if tag == 0 || value_words > BUFFER_WORDS - OVERHEAD_WORDS {
    return Err(PropertyError::InvalidRequest);
  }

  // Two message header words, three tag header words, payload, and a zero end tag.
  // Both request codes are zero. Firmware reuses the same value area for its reply.
  let mut storage = [0; BUFFER_WORDS];
  let words = &mut storage[..value_words + OVERHEAD_WORDS];
  let size_bytes = size_of_val(words) as u32;
  let value_bytes = (value_words * size_of::<u32>()) as u32;
  words[0] = size_bytes;
  words[2] = tag;
  words[3] = value_bytes;
  words[VALUE_OFFSET..VALUE_OFFSET + input.len()].copy_from_slice(input);

  mailbox
    .exchange(clock, CHANNEL, words)
    .map_err(PropertyError::Mailbox)?;

  if words[0] != size_bytes {
    return Err(PropertyError::InvalidResponse);
  }
  match words[1] {
    SUCCESS => {}
    PARSE_ERROR => return Err(PropertyError::Rejected),
    _ => return Err(PropertyError::InvalidResponse),
  }
  if words[2] != tag || words[3] != value_bytes || words[VALUE_OFFSET + value_words] != 0 {
    return Err(PropertyError::InvalidResponse);
  }
  let response = words[4];
  let response_bytes =
    response.get_field::<{ RESPONSE_LENGTH.offset }, { RESPONSE_LENGTH.width }>();
  // Firmware can ignore unsupported tags. Some implementations also
  // acknowledge the tag with an empty result.
  if !response.has_any(RESPONSE_BIT) || (N > 0 && response_bytes == 0) {
    return Err(PropertyError::Unsupported);
  }
  // The length can describe a newer response that firmware truncated to our
  // buffer. We only read the known prefix, which must be present in full.
  if response_bytes < (N * size_of::<u32>()) as u32 {
    return Err(PropertyError::InvalidResponse);
  }
  let mut payload = [0; N];
  payload.copy_from_slice(&words[VALUE_OFFSET..VALUE_OFFSET + N]);
  Ok(payload)
}
