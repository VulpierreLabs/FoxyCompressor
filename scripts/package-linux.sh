#!/usr/bin/env sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
architecture=$(uname -m)
bundle_name="foxycompressor-linux-${architecture}"
dist_dir="$root/dist"
archive="$dist_dir/$bundle_name.tar.gz"

if [ ! -x "$root/target/release/foxycompressor" ] ||
   [ ! -x "$root/target/release/foxycompressor-gui" ]; then
    echo "Release binaries not found. Run 'cargo build --release --bins' first." >&2
    exit 1
fi

mkdir -p "$dist_dir"
temp_dir=$(mktemp -d "$dist_dir/.package.XXXXXX")
trap 'rm -rf "$temp_dir"' EXIT HUP INT TERM
bundle_dir="$temp_dir/$bundle_name"
mkdir -p "$bundle_dir"
cp "$root/target/release/foxycompressor" "$bundle_dir/"
cp "$root/target/release/foxycompressor-gui" "$bundle_dir/"
cp -R "$root/assets" "$bundle_dir/"
cp "$root/README.md" "$root/LICENSE" "$bundle_dir/"
chmod 755 "$bundle_dir/foxycompressor" "$bundle_dir/foxycompressor-gui"

tar -C "$temp_dir" -czf "$temp_dir/$bundle_name.tar.gz" "$bundle_name"
mv -f "$temp_dir/$bundle_name.tar.gz" "$archive"
echo "Created $archive"
