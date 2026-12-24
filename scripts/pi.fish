#!/usr/bin/env fish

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
    printf '%s\n' 'Usage: scripts/pi.fish [deploy [MOUNT_POINT] | build | serial [PORT]]

  deploy  Build and copy boot files to a mounted removable FAT partition.
          The script prompts for a mount point by default. Existing Pi boot
          files with matching names are replaced.
  build   Assemble the boot files in target/pi-boot.
  serial  Open picocom at 115200 baud, 8N1, with flow control disabled.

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

# Print the mount ID and device so deployment can recheck both after the build.
function removable_mount --argument-names destination
    switch "$destination"
        case / /boot '/boot/*' /efi '/efi/*'
            return 1
    end

    set -l fields (findmnt --first-only --raw --noheadings --mountpoint "$destination" \
        --types vfat --output ID,SOURCE,FSROOT | string split -n ' ')
    set -l source "$fields[2]"
    if test "$fields[3]" != /; or not test -b "$source"
        return 1
    end

    for entry in (lsblk --inverse --raw --noheadings --paths --output PATH,TYPE,RM,TRAN -- "$source")
        set -l device (string split -n ' ' -- "$entry")
        test "$device[2]" = disk; or continue

        set -l media_type
        set -l media_type_path "/sys/class/block/"(path basename -- "$device[1]")"/device/type"
        if test -r "$media_type_path"
            read media_type <"$media_type_path"
        end
        if test "$device[3]" = 1; or test "$device[4]" = usb; or test "$media_type" = SD
            printf '%s %s\n' "$fields[1]" "$source"
            return 0
        end
    end
    return 1
end

function select_mount
    set -l mounts
    for encoded_mount in (findmnt --raw --noheadings --types vfat --output TARGET)
        # findmnt --raw encodes spaces and other special characters as \xNN.
        set -l mount (printf '%b' "$encoded_mount" | string collect --no-trim-newlines)
        if removable_mount "$mount" >/dev/null
            set -a mounts "$mount"
        end
    end

    set -q mounts[1]; or die 'Mount the FAT partition on your SD card and rerun the script.'
    printf 'Select the SD card mount point to receive the Pi boot files.\n' >&2
    choose $mounts
end

function assemble_boot_files
    set -l objcopy (command -v llvm-objcopy)
    if not set -q objcopy[1]
        set -l rust_host (rustc -vV | string replace --filter --regex '^host: ' '')
        set objcopy (rustc --print sysroot)"/lib/rustlib/$rust_host/bin/llvm-objcopy"
        test -x "$objcopy"; or die 'Install llvm-objcopy or run rustup component add llvm-tools-preview.'
    end

    cargo os-pi-release --target "$rust_target" --target-dir "$target_dir/pi-build"
    or die 'The Raspberry Pi kernel build failed.'
    "$objcopy" -O binary "$target_dir/pi-build/$rust_target/release/sentinel-os" "$staging/kernel8.img"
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
        test (count $argv) -le 2; or die 'Usage: scripts/pi.fish deploy [MOUNT_POINT]'
        set destination "$argv[2]"
        if test -z "$destination"
            set destination (select_mount | string split0); or exit 1
        end
        set destination (realpath -ez -- "$destination" | string split0)
        or die 'The selected mount point does not exist.'
        set mount_identity (removable_mount "$destination")
        or die "Expected a mounted removable FAT partition at $destination."
        if not test -w "$destination"
            set -l mount_options (findmnt --first-only --noheadings --mountpoint "$destination" --output OPTIONS)
            if string match --quiet --regex '(^|,)ro(,|$)' -- "$mount_options"
                die "The FAT partition at $destination is mounted read-only. Mount it read-write before deploying."
            end

            set -l mount_fields (string split --max 1 ' ' -- "$mount_identity")
            set -l mount_path (string escape -- "$destination")
            set -l mount_device (string escape -- "$mount_fields[2]")
            printf 'Error: The mount point is not writable by your user at %s.\n' "$destination" >&2
            printf 'Mount the FAT partition with your user and group IDs, then rerun deploy.\n' >&2
            printf '  sudo umount -- %s && sudo mount -t vfat -o uid=%s,gid=%s -- %s %s\n' \
                "$mount_path" (id -u) (id -g) "$mount_device" "$mount_path" >&2
            exit 1
        end
    case build
        test (count $argv) -eq 1; or die 'Usage: scripts/pi.fish build'
        set destination "$target_dir/pi-boot"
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
