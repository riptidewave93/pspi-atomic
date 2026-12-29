#!/bin/bash
set -euo pipefail

fetch() {
    if [ ! -d "$1/.git" ]; then
        git init -q "$1"
    fi
    git -C "$1" fetch -q --depth 1 "$2" "$3"
    git -C "$1" checkout -q -f FETCH_HEAD
    git -C "$1" clean -qfdx
}

cd /build
fetch linux https://github.com/raspberrypi/linux "$KERNEL_COMMIT"
fetch pspi https://github.com/othermod/PSPi-Version-6 "$PSPI_COMMIT"

for p in mono_mix pipewire_hwptr_interpolation pcm_pause; do
    git -C linux apply "/build/pspi/rpi/audio/snd-bcm2835-mono/$p.patch"
done
git -C linux apply /build/pspi/rpi/audio/rp1-aout-mono/mono_mix.patch
git -C linux apply /src/kernel/dwc2-role-switch.patch
cp pspi/rpi/battery/module/pspi_battery.c linux/drivers/power/supply/
echo 'obj-m += pspi_battery.o' >> linux/drivers/power/supply/Makefile

export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- LOCALVERSION=
obj=/build/obj
make -C linux O="$obj" bcm2711_defconfig
linux/scripts/kconfig/merge_config.sh -m -O "$obj" "$obj/.config" /src/kernel/pspi.config
make -C linux O="$obj" olddefconfig
make -C linux O="$obj" -j"$(nproc)" vmlinuz.efi modules dtbs
kver=$(make -s -C linux O="$obj" kernelrelease)

stage=/build/stage
rm -rf "$stage"
make -C linux O="$obj" INSTALL_MOD_PATH="$stage/usr" INSTALL_MOD_STRIP=1 modules_install
rm -f "$stage/usr/lib/modules/$kver/build" "$stage/usr/lib/modules/$kver/source"
cp "$obj/arch/arm64/boot/vmlinuz.efi" "$stage/usr/lib/modules/$kver/vmlinuz"
cp "$obj/.config" "$stage/usr/lib/modules/$kver/config"

dtb="$stage/usr/lib/pspi/dtb"
mkdir -p "$dtb/overlays"
cp "$obj"/arch/arm64/boot/dts/broadcom/bcm271[12]*.dtb "$dtb/"
cp "$obj"/arch/arm64/boot/dts/overlays/*.dtbo "$obj/arch/arm64/boot/dts/overlays/overlay_map.dtb" linux/arch/arm/boot/dts/overlays/README "$dtb/overlays/"
for f in pspi/rpi/lcd/*.dts pspi/rpi/audio/*kernel6+.dts pspi/rpi/pcie/*.dts; do
    cpp -nostdinc -x assembler-with-cpp -undef -D__DTS__ -I linux/include "$f" \
        | "$obj/scripts/dtc/dtc" -@ -Hepapr -I dts -O dtb -Wno-unit_address_vs_reg \
            -o "$dtb/overlays/$(basename "$f" .dts).dtbo" -
done

mkdir -p "$stage/usr/share/licenses/kernel-pspi"
cp -r linux/COPYING linux/LICENSES "$stage/usr/share/licenses/kernel-pspi/"

rm -rf /build/rpmbuild
rpmbuild -bb --target aarch64 \
    --define "_topdir /build/rpmbuild" \
    --define "kver $kver" \
    --define "kversion ${kver%%-*}" \
    --define "krelease 1.${KERNEL_COMMIT:0:12}" \
    --define "stage $stage" \
    /src/kernel/kernel-pspi.spec
mkdir -p /src/out/rpms
rm -f /src/out/rpms/kernel-pspi-*.rpm
cp /build/rpmbuild/RPMS/aarch64/kernel-pspi-*.rpm /src/out/rpms/
