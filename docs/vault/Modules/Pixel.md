# Pixel
Draw pixel art and animate sprites frame by frame.
Files: .kpixel · Modelled on: Aseprite

## Design
- Layers live in the timeline (rows = layers, columns = frames), not in a side panel: that is how Aseprite users expect it.
- Export is the one main action; every export format sits behind it.

## Architecture
- A .kpixel file is a zip with one PNG per cel, so git can merge two people's work cel by cel.
