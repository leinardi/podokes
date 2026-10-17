LIB=/run/host/usr/lib/x86_64-linux-gnu
fio(){ /run/host/usr/lib64/ld-linux-x86-64.so.2 --library-path $LIB:$LIB/ceph /run/host/usr/bin/fio "$@"; }
D="$1"
echo "id:"; grep -E 'name|filesystems' /.flatpak-info
ls -la "$D"
fio --version
for e in psync libaio io_uring; do echo "== $e direct"; fio --name=p --filename="$D/probe" --size=8M --bs=4k --rw=randwrite --direct=1 --iodepth=8 --ioengine=$e --thread --output-format=terse --terse-version=3 2>&1 | cut -c1-160; done
echo "== fallocate"; fallocate -l 4M "$D/fa" && echo ok
stat -f -c 'fstype=%T bsize=%S free=%a' "$D"
findmnt -T "$D" 2>&1 || grep -E ' /run/(user|flatpak)' /proc/self/mountinfo
echo "== xattr"; getfattr -n user.document-portal.host-path --only-values "$D" 2>&1; echo
echo "== sysfs"; ls /sys/block 2>&1 | grep -v loop | tr '\n' ' '; cat /sys/block/nvme0n1/device/model /sys/block/nvme0n1/device/current_link_speed 2>&1; cat /sys/block/nvme0n1/device/device/current_link_speed 2>&1; ls /sys/bus/usb/devices 2>&1 | head -5; cat /sys/bus/usb/devices/usb1/speed 2>&1
echo "== dev"; ls /dev/nvme* /dev/sd* 2>&1 | head
echo "== udisks"; gdbus call --system --dest org.freedesktop.UDisks2 --object-path /org/freedesktop/UDisks2/Manager --method org.freedesktop.DBus.Peer.Ping 2>&1 | head -3
rm -f "$D/probe" "$D/fa"
