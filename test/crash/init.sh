#!/bin/bash
# Boots systemd in the container with the image's own units and stand-in daemons, then crash-test.service runs run.sh.
set -euo pipefail
mount -o remount,rw /sys/fs/cgroup
units=/usr/lib/systemd/system
cd /rootfs/usr/lib/systemd
cp system/{pspi-gamepad.service,pspi-battery.service,pspi-session.service,pspi-usb-storage.service,var-mnt-data.mount} system/crash-* $units/
cp -r system/pspi-.service.d system/systemd-coredump@.service.d $units/
cp user/crash-report@.service /usr/lib/systemd/user/
cp -r user/pipewire.service.d /usr/lib/systemd/user/
install -D -t /usr/libexec/pspi /rootfs/usr/libexec/pspi/crash-*
echo 'pspi:x:1000:1000:PSPi:/var/home/pspi:/bin/bash' >> /etc/passwd
echo 'pspi:x:1000:' >> /etc/group
echo 'pspi:*:::::::' >> /etc/shadow
sed -i 's/^systemd-journal:.*:$/&pspi/' /etc/group
echo IMAGE_VERSION=test >> /usr/lib/os-release
grep pspi-crash /rootfs/usr/lib/tmpfiles.d/pspi.conf > /usr/lib/tmpfiles.d/pspi.conf
mkdir -p /var/log/journal /var/mnt/data /var/home/pspi /data
chown pspi:pspi /var/home/pspi /data

printf '#!/bin/bash\necho "audit: type=1123 cmd=secret"\necho "Joining PSPi Test, psk=12345678"\necho "wrong Password: hunter two"\nexec sleep infinity\n' > /usr/libexec/pspi/gamepad
printf '#!/bin/bash\nif [ -e /run/broken ]; then exit 3; fi\nexec sleep infinity\n' > /usr/libexec/pspi/battery_monitor
chmod 755 /usr/libexec/pspi/*
mkdir -p $units/var-mnt-data.mount.d $units/pspi-session.service.d
sed -i '/^Requires=/d' $units/var-mnt-data.mount
printf '[Mount]\nWhat=/data\nType=none\nOptions=bind\n' > $units/var-mnt-data.mount.d/test.conf
printf '[Service]\nUser=\nPAMName=\nTTYPath=\nStandardInput=null\nUtmpIdentifier=\nExecStartPre=\nExecStart=\nExecStart=/bin/sh -c "trap \\"exit 0\\" TERM USR1; while :; do sleep 0.1; done"\n' > $units/pspi-session.service.d/test.conf
printf '[Service]\nExecStart=/usr/bin/sleep infinity\nRestart=on-failure\n' > /usr/lib/systemd/user/pipewire.service
printf '[Service]\nExecStart=\nExecStart=/bin/sh /run/core.sh\nStateDirectory=\nTemporaryFileSystem=\n' > $units/systemd-coredump@.service.d/test.conf
printf '[Unit]\nAfter=multi-user.target\n[Service]\nType=oneshot\nExecStart=/test/run.sh\nStandardOutput=tty\nStandardError=tty\nTTYPath=/dev/console\n[Install]\nWantedBy=multi-user.target\n' > $units/crash-test.service
systemctl -q enable crash-test.service crash-save.path var-mnt-data.mount pspi-gamepad.service pspi-battery.service
systemctl set-default -q multi-user.target
exec /sbin/init --show-status=0 --log-target=journal-or-kmsg
