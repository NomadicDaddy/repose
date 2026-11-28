#!/usr/bin/env bash
# Regenerates repose's icon files from repose.svg (program-icon clause 4). Needs ImageMagick 7
# (`magick`). Writes repose-256.png, which the window loads as its icon, and repose.ico, which
# crates/app/build.rs compiles into the Windows executable, holding 16, 20, 24, 32, 40, 48, 64
# and 256 px. Run it from anywhere; commit the files it writes with the change to repose.svg.
#
# Every render strips ImageMagick's text and time chunks (date:create, date:modify, tIME), so no
# build date reaches the PNG or the executable. ImageMagick writes every ICO image as an
# uncompressed bitmap, so the 256 px one is then replaced with repose-256.png's own bytes, the
# PNG-in-ICO form Windows reads at that size; the smaller images stay bitmaps.
set -euo pipefail
cd "$(dirname "$0")"
render() {
	magick -background none -density 384 repose.svg -resize "$1x$1" \
		-strip -define png:exclude-chunk=tEXt,zTXt,iTXt,tIME "$2"
}
render 256 repose-256.png
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
files=()
for s in 16 20 24 32 40 48 64 256; do
	render "$s" "$work/$s.png"
	files+=("$work/$s.png")
done
magick "${files[@]}" "$work/bitmaps.ico"

# Little-endian unsigned integer of $2 bytes at offset $1 of file $3.
le() {
	local value=0 shift_by=0 byte
	for byte in $(od -An -tu1 -j "$1" -N "$2" "$3"); do
		value=$((value + (byte << shift_by)))
		shift_by=$((shift_by + 8))
	done
	echo "$value"
}
entry=$((6 + 16 * 7)) # the eighth ICONDIRENTRY, 256 px
ico="$work/bitmaps.ico"
if [ "$(le 4 2 "$ico")" -ne 8 ] || [ "$(le "$entry" 1 "$ico")" -ne 0 ]; then
	echo "make-icon: expected eight images with 256 px last" >&2
	exit 1
fi
offset=$(le $((entry + 12)) 4 "$ico")
if [ $((offset + $(le $((entry + 8)) 4 "$ico"))) -ne "$(wc -c <"$ico")" ]; then
	echo "make-icon: the 256 px image does not end the file" >&2
	exit 1
fi
size=$(wc -c <repose-256.png)
head -c "$offset" "$ico" >"$work/repose.ico"
cat repose-256.png >>"$work/repose.ico"
printf "$(printf '\\%03o' $((size & 255)) $(((size >> 8) & 255)) $(((size >> 16) & 255)) \
	$(((size >> 24) & 255)))" | dd of="$work/repose.ico" bs=1 seek=$((entry + 8)) conv=notrunc \
	status=none
mv "$work/repose.ico" repose.ico
magick identify repose.ico
