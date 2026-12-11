# Guest images

## blob.bin

32 bytes of arm64 machine code, built from `../../c/blob.S`:

```
make blob
```

Loads at guest `0x1000`, computes 2+2, writes `'4'` to `0x2000` (an MMIO exit), then asks
PSCI to power off.

## Image

An Alpine Linux arm64 kernel, `linux-virt`, from the 3.21 netboot tree:

```
https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/aarch64/netboot/vmlinuz-virt
```

The download is 9.7 MB, a PE32+ EFI executable with a gzip-compressed payload. The `Image`
here is the payload decompressed: 34.7 MB, `text_offset = 0`, `image_size = 0x2120000`,
arm64 magic `ARM\x64` at `0x38`.

To rebuild it from a fresh download:

```
# the gzip stream does not start at offset 0; find it
python3 - <<'PY'
import re
d = open("vmlinuz-virt", "rb").read()
print([m.start() for m in re.finditer(b"\x1f\x8b\x08", d)][:4])
PY

tail -c +52153 vmlinuz-virt | gunzip -c > Image
```

The offset changes between builds, so always locate the stream rather than reusing `52152`.

Load at a 2 MiB aligned address; entry is that address plus `text_offset`, which is 0 here.
`rust/MILESTONES.md` has the full address map and command line.
