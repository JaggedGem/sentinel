#!/usr/bin/env fish
# Prepare the Pi boot partition from a raw image and a matching firmware set. DTB means
# device tree blob.
#
# References
# - [Installation procedure](../README.md#install-the-chainloader-on-the-sd-card-once)
# - [Pinned firmware boot directory](https://github.com/raspberrypi/firmware/tree/9e4cd2592a1012a79b70e1abe6ed71953c4a0c37/boot)


function die
    printf 'Error: %s\n' "$argv" >&2
    exit 1
end

set -l script_dir (path dirname -- (status filename))
set -g repo_root (realpath -ez -- "$script_dir/.." | string split0)
or die 'Could not locate the repository.'
set -g target_dir "$repo_root/target"
set -g rust_target aarch64-unknown-none-softfloat
# Keep start.elf and fixup.dat from the same official firmware revision.
set -l firmware_revision 9e4cd2592a1012a79b70e1abe6ed71953c4a0c37
set -g firmware_url "https://raw.githubusercontent.com/raspberrypi/firmware/$firmware_revision/boot"
set -g firmware_files bootcode.bin start.elf fixup.dat bcm2710-rpi-3-b-plus.dtb overlays/disable-bt.dtbo
set -g boot_files $firmware_files kernel8.img config.txt

function usage
    printf '%s\n' 'Usage: scripts/pi.fish [deploy [--chainloader] [DEVICE_OR_MOUNT] | build [--chainloader] | serial [PORT]]

  deploy  Build and copy boot files to a removable FAT partition.
          Select a partition from the menu, or pass its device or mount path.
          The script mounts the selected partition if needed. Existing Pi
          boot files with matching names are replaced.
  build   Assemble the boot files in target/pi-boot.
  serial  Open picocom at 115200 baud, 8N1, with flow control disabled.

Use --chainloader with build or deploy to boot the chainloader.
The chainloader build goes to target/pi-chainloader-boot.

Running without arguments selects deploy.'
end

function choose
    set -l indices (seq (count $argv))
    for index in $indices
        printf '  %s) %s\n' "$index" "$argv[$index]" >&2
    end

    while true
        printf 'Enter a number: ' >&2
        read -l choice; or die 'Selection cancelled.'
        if contains -- "$choice" $indices
            printf '%s\0' "$argv[$choice]"
            return 0
        end
        printf 'Enter a number from the list.\n' >&2
    end
end

function system_mount --argument-names destination
    switch "$destination"
        case / /boot '/boot/*' /efi '/efi/*'
            return 0
    end
    return 1
end

function removable_device --argument-names source
    test -b "$source"; or return 1
    for entry in (lsblk --inverse --raw --noheadings --paths --output PATH,TYPE,RM,TRAN -- "$source")
        set -l device (string split -n ' ' -- "$entry")
        test "$device[2]" = disk; or continue

        set -l media_type
        set -l media_type_path "/sys/class/block/"(path basename -- "$device[1]")"/device/type"
        if test -r "$media_type_path"
            read media_type <"$media_type_path"
        end
        if test "$device[3]" = 1; or test "$device[4]" = usb; or test "$media_type" = SD
            set -l mounts (lsblk --raw --noheadings --output MOUNTPOINTS -- "$device[1]")
            or return 1
            for mount in $mounts
                system_mount "$mount"; and return 1
            end
            return 0
        end
    end
    return 1
end

# Print the mount ID and device so deployment can recheck both after the build.
function removable_mount --argument-names destination expected_source
    system_mount "$destination"; and return 1
    set -l fields (findmnt --first-only --raw --noheadings --mountpoint "$destination" \
        --types vfat --output ID,SOURCE,FSROOT | string split -n ' ')
    set -l source "$fields[2]"
    if test -n "$expected_source"; and test "$source" != "$expected_source"
        return 1
    end
    test "$fields[3]" = /; and removable_device "$source"; or return 1
    printf '%s %s\n' "$fields[1]" "$source"
end

function device_mounts --argument-names source
    for encoded_mount in (findmnt --raw --noheadings --source "$source" --output TARGET)
        # findmnt --raw encodes spaces and other special characters as \xNN.
        printf '%b\0' "$encoded_mount"
    end
end

function select_device
    set -l choices
    set -l devices
    set -l identities
    for entry in (lsblk --raw --noheadings --paths --output PATH,FSTYPE,SIZE,MAJ:MIN,UUID)
        set -l fields (string split --max 3 ' ' -- "$entry")
        set -l source "$fields[1]"
        test "$fields[2]" = vfat; and removable_device "$source"; or continue
        set -l mounts (device_mounts "$source" | string split0)
        set -l location unmounted
        if set -q mounts[1]
            set location
            for mount in $mounts
                if removable_mount "$mount" "$source" >/dev/null
                    set location (string escape -- "$mount")
                    break
                end
            end
            set -q location[1]; or continue
        end
        set -a choices "$source ($fields[3]) — $location"
        set -a devices "$source"
        set -a identities "$fields[4]"
    end
    set -q choices[1]; or die 'No removable FAT partitions found. Insert the SD card and try again.'
    printf 'Select the SD card partition to receive the Pi boot files.\n' >&2
    set -l selected (choose $choices | string split0); or return 1
    set -l index (contains --index -- "$selected" $choices)
    printf '%s\0' "$devices[$index]" "$identities[$index]"
end

function mount_device --argument-names source expected_device
    removable_device "$source"; or die "Expected a removable device at $source."
    set -l fields (lsblk --nodeps --raw --noheadings --output FSTYPE,RO,MAJ:MIN,UUID -- "$source" | string split --max 2 ' ')
    test "$fields[1]" = vfat; or die "Expected a FAT partition at $source."
    test "$fields[2]" = 0; or die "The device $source is read-only."
    if test -n "$expected_device"; and test "$fields[3]" != "$expected_device"
        die 'The selected SD card changed. Select it again.'
    end

    set -l mounts (device_mounts "$source" | string split0)
    for mount in $mounts
        if removable_mount "$mount" "$source" >/dev/null; and test -w "$mount"
            printf '%s\0' "$mount"
            return 0
        end
    end

    command -q udisksctl; or die 'Install UDisks to mount the SD card automatically.'
    if set -q mounts[1]
        test (count $mounts) -eq 1; and removable_mount "$mounts[1]" "$source" >/dev/null
        or die "Could not identify a single mount of $source to reopen for writing."
        printf 'Remounting %s for write access.\n' "$source" >&2
        udisksctl unmount --block-device "$source" >&2; or die "Could not unmount $source."
    end
    udisksctl mount --block-device "$source" --options rw >&2; or die "Could not mount $source."
    for mount in (device_mounts "$source" | string split0)
        if removable_mount "$mount" "$source" >/dev/null
            printf '%s\0' "$mount"
            return 0
        end
    end
    die "Could not find the mount point for $source."
end

function assemble_boot_files
    set -l objcopy (command -v llvm-objcopy)
    if not set -q objcopy[1]
        set -l rust_host (rustc -vV | string replace --filter --regex '^host: ' '')
        set objcopy (rustc --print sysroot)"/lib/rustlib/$rust_host/bin/llvm-objcopy"
        test -x "$objcopy"; or die 'Install llvm-objcopy or run rustup component add llvm-tools-preview.'
    end

    set -l platform_flags
    if test "$boot_package" = sentinel-os
        set platform_flags --no-default-features --features rpi3
    end
    set -l build_dir "$target_dir/pi-build"
    cargo build --release -p "$boot_package" $platform_flags --target "$rust_target" --target-dir "$build_dir"
    or die "The Raspberry Pi build failed for $boot_package."
    "$objcopy" -O binary "$build_dir/$rust_target/release/$boot_package" "$staging/kernel8.img"
    or die 'Could not generate kernel8.img.'
    cp -- "$repo_root/apps/sentinel-os/boot/rpi3/config.txt" "$staging/config.txt"
    or die 'Could not copy the Raspberry Pi boot config.'
    test -s "$staging/config.txt"; or die 'The Raspberry Pi boot config is empty.'

    mkdir -- "$staging/overlays"; or die 'Could not create the staging overlays directory.'
    for file in $firmware_files
        printf 'Downloading %s\n' "$file"
        curl --fail --location --silent --show-error --retry 2 --connect-timeout 10 \
            --max-time 60 --output "$staging/$file" "$firmware_url/$file"
        or die "Could not download $file."
        test -s "$staging/$file"; or die "Firmware download was empty for $file."
    end
end

function install_boot_files --argument-names destination expected_mount
    cd -- "$destination"; or die "Could not open $destination."
    if test -n "$expected_mount"
        test "$(removable_mount "$PWD")" = "$expected_mount"
        or die 'The selected SD card changed during the build.'
    end

    begin
        flock --exclusive 3; or die "Could not lock $destination."
        not test -L overlays; or die 'The destination overlays path is a symbolic link.'

        # Copy the whole bundle before replacing any files on the destination.
        set -g install_staging (mktemp -d -- .sentinel-boot.XXXXXX)
        or die "Could not create a staging directory in $destination."
        mkdir -- "$install_staging/overlays"; or die 'Could not stage the overlays directory.'
        for file in $boot_files
            not test -L "$file"; or die "Cannot replace $file in $destination."
            if test -e "$file"; and not test -f "$file"
                die "Cannot replace $file in $destination."
            end
            cp -- "$staging/$file" "$install_staging/$file"
            or die "Could not stage $file on $destination."
        end

        mkdir -p -- overlays; or die "Could not create the overlays directory in $destination."
        for file in $boot_files
            mv -fT -- "$install_staging/$file" "$file"
            or die "Could not replace $file in $destination."
        end
        rmdir -- "$install_staging/overlays" "$install_staging"
        or die 'Could not clear the destination staging directory.'
        set -e install_staging
        if test -n "$expected_mount"
            sync -f -- .; or die "Could not sync $destination."
        end
    end 3<.
    or die "Could not install the boot files in $destination."
end

function open_serial --argument-names port
    command -q picocom; or die 'Install picocom with sudo pacman -S picocom.'
    if test -z "$port"
        set -l ports /dev/ttyUSB* /dev/ttyACM*
        switch (count $ports)
            case 0
                die 'Plug in the USB-to-TTL adapter and rerun the serial command.'
            case 1
                set port "$ports[1]"
            case '*'
                set port (choose $ports | string split0); or exit 1
        end
    end
    test -c "$port"; or die "No serial device at $port."

    set -l serial_command picocom --baud 115200 --databits 8 --parity n --stopbits 1 --flow n "$port"
    printf 'Opening %s. Exit with Ctrl+A, then Ctrl+X.\n' "$port"
    if not test -r "$port"; or not test -w "$port"
        exec sudo -- $serial_command
    end
    exec $serial_command
end

set -l action deploy
if set -q argv[1]
    set action "$argv[1]"
end
set -g boot_package sentinel-os
set -l boot_dir "$target_dir/pi-boot"
if contains -- "$action" build deploy; and test "$argv[2]" = --chainloader
    set boot_package sentinel-chainloader
    set boot_dir "$target_dir/pi-chainloader-boot"
    set -e argv[2]
end
set -l destination
set -l mount_identity
switch "$action"
    case -h --help
        usage
        exit 0
    case serial
        test (count $argv) -le 2; or die 'Usage: scripts/pi.fish serial [PORT]'
        open_serial "$argv[2]"
        exit $status
    case deploy
        test (count $argv) -le 2; or die 'Usage: scripts/pi.fish deploy [--chainloader] [DEVICE_OR_MOUNT]'
        set -l requested "$argv[2]"
        set -l device_identity
        if test -z "$requested"
            set -l selection (select_device | string split0); or exit 1
            set requested "$selection[1]"
            set device_identity "$selection[2]"
        end
        set requested (realpath -ez -- "$requested" | string split0)
        or die 'The selected device or mount point does not exist.'
        set -l source "$requested"
        if test -b "$requested"
            set destination (mount_device "$source" "$device_identity" | string split0); or exit 1
        else
            set destination "$requested"
            set mount_identity (removable_mount "$destination")
            or die "Expected a mounted removable FAT partition at $destination."
            set -l fields (string split --max 1 ' ' -- "$mount_identity")
            set source "$fields[2]"
            if not test -w "$destination"
                set destination (mount_device "$source" | string split0); or exit 1
            end
        end
        set mount_identity (removable_mount "$destination" "$source")
        or die "Expected a mounted removable FAT partition at $destination."
        test -w "$destination"; or die "The FAT partition at $destination is not writable."
    case build
        test (count $argv) -eq 1; or die 'Usage: scripts/pi.fish build [--chainloader]'
        set destination "$boot_dir"
        mkdir -p -- "$destination"; or die "Could not create $destination."
    case '*'
        usage >&2
        exit 1
end

cd -- "$repo_root"; or die "Could not open $repo_root."
mkdir -p -- "$target_dir"; or die "Could not create $target_dir."
set -g staging (mktemp -d -- "$target_dir/.pi-boot.XXXXXX"); or die 'Could not stage the Pi boot files.'
set -g install_staging

function clean_staging --on-event fish_exit
    if set -q install_staging[1]
        rm -rf -- "$install_staging"
    end
    rm -rf -- "$staging"
end

assemble_boot_files
install_boot_files "$destination" "$mount_identity"

printf 'Pi boot files are ready in %s.\n' "$destination"
if test "$action" = deploy
    printf 'Writes have been synced. You can unmount and eject the SD card.\n'
end
