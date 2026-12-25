#!/bin/sh
# Executed as PID 1 inside the read-only guest after Debian initramfs.
set -eu
[ -r /proc/cmdline ] || mount -t proc proc /proc
[ -d /sys/class ] || mount -t sysfs sysfs /sys
[ -c /dev/null ] || mount -t devtmpfs devtmpfs /dev
mkdir -p /dev/pts /dev/shm
mount -t devpts -o mode=0620,ptmxmode=0666 devpts /dev/pts
mount -t tmpfs -o size=64m,nosuid,nodev,noexec tmpfs /dev/shm
mount -t tmpfs -o mode=1777,size=128m,nr_inodes=4096,nosuid,nodev,noexec tmpfs /tmp
size=$(sed -n 's/.*boots_work=\([0-9]*\).*/\1/p' /proc/cmdline)
test "$size" -ge 1 && test "$size" -le 128 || exit 1
mount -t tmpfs -o "size=${size}m,nr_inodes=1024,uid=10001,gid=10001,mode=0700,nosuid,nodev,noexec" tmpfs /work
cd /work
exec /usr/bin/python3 -I /opt/vm_guest.py
