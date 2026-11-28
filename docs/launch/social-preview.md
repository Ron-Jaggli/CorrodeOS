# Social preview image (1280 x 640)

The image is [`docs/img/social-preview.png`](../img/social-preview.png): a real
frame of the kernel's permission prompt from `./corrode demo-capture`, with
three lines of text added along the bottom. Upload it by hand under Settings,
General, Social preview. The notes below are the spec it was made to.

Upload under Settings, General, Social preview. GitHub asks for at least
640 x 320 and recommends 1280 x 640, under 1 MB, PNG or JPG. Keep the
important content 40 px inside every edge, since some sites crop.

## What to show

Left two-thirds, one real screenshot of the desktop from `./corrode screenshot`
(or a frame from the demo GIF) with the terminal open showing `grant ps` and the
kernel's prompt. It must be a real capture; do not mock one up.

Right third, plain text on the desktop's dark background, in this order:

1. **CorrodeOS** (large)
2. `A capability microkernel in Rust` (medium)
3. `x86_64 · runs Windows console programs` (medium)
4. A bottom strip, high contrast: **QEMU only. Not for real hardware.**

## Rules

- No logo, star count, download count, or "production ready" wording.
- No claim that is not in the README. The four lines above are all it needs.
- Text at least 36 px at 1280 wide, so it is legible as a 280 px thumbnail.
- Check the 280 px thumbnail and the dark and light GitHub themes before
  uploading.
