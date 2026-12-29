#!/bin/bash
set -euo pipefail

image=$1
archive=$2
out=$3
owner=$4
esp_type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B

podman load -i "$archive"
rm -rf "$out"
mkdir -p "$out"
podman run --rm --privileged \
    --security-opt label=type:unconfined_t \
    -v "$(dirname "$(realpath "$0")")/config.toml:/config.toml:ro" \
    -v "$out:/output" \
    -v /var/lib/containers/storage:/var/lib/containers/storage \
    quay.io/centos-bootc/bootc-image-builder@sha256:705513cdf429c3c02828b213a40ae37990499dcd95870ba70a64c505b2a43e5d \
    --type raw --target-arch arm64 --rootfs ext4 "$image"

raw="$out/image/disk.raw"
part_type=$(sfdisk --part-type "$raw" 1)
if [ "$part_type" != "$esp_type" ]; then
    echo "partition 1 is $part_type, not the ESP" >&2
    exit 1
fi

payload=$(mktemp -d)
podman run --rm "$image" tar -C /usr/lib/pspi/esp -c . | tar -x -C "$payload"
offset=$(( $(partx -g -o START -n 1 "$raw") * 512 ))
MTOOLS_SKIP_CHECK=1 mcopy -s -o -i "$raw@@$offset" "$payload"/* ::/
rm -rf "$payload"

loop=$(losetup -P --show -f "$raw")
e2fsck -fp "${loop}p3"
resize2fs -M "${loop}p3"
sectors=$(dumpe2fs -h "${loop}p3" 2> /dev/null | awk -F: '/^Block count/ {c = $2} /^Block size/ {s = $2} END {print int((c * s / 512 + 2047) / 2048) * 2048}')
losetup -d "$loop"
start=$(partx -g -o START -n 3 "$raw")
echo ", $sectors" | sfdisk -N 3 "$raw"
table=$(sfdisk -d "$raw" | sed '/^last-lba:/d')
truncate -s $(((start + sectors + 2048) * 512)) "$raw"
echo "$table" | sfdisk "$raw"

mv "$raw" "$out/pspi-atomic.img"
rm -rf "$out/image"
chown -R "$owner" "$out"
