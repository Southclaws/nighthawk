# Six brush studies

Run these commands from this folder with Nighthawk 1.2 or newer on PATH. Each script uses `oils.toml`.

```sh
nighthawk check -c oils.toml headland.nh
nighthawk render -c oils.toml headland.nh -o full.png --height relief.png --lit preview.png --material maps
nighthawk render -c oils.toml headland.nh --section water -o water.png
```

- **tips.nh** • Flat, square, angled, knife and worn flat brushes. The first two rows press the same tips at different angles. The third row pulls and fades the paint. Look at the lit preview to see the knife lip.
- **blend.nh** • From the top, untouched dry paint, a 12-pixel pull, a 94-pixel pull and the same long pull with stronger grain preservation. Reverse the endpoints to pull yellow into rust.
- **arcs.nh** • Compare a thin bright core over a wider dim halo with a single fine line. Try --scale 2 --size 840 for supersampling.
- **contact.nh** • Fixed contact, descending contact and a glaze with rising contact and falling opacity. Compare colour and relief.
- **soundings.nh** • Swap the two values after `contact across` to turn the cloud edge over. The reflection uses a calm base and 840 narrow patches. Try changing the count to 1 or doubling the horizontal offsets.
- **headland.nh** • The sky, water and headland sections paint in sequence. Isolate one with --section. The dark pines are silhouettes against the sunset and nearly disappear on the plain dark ground. Change the scale of a pine or adjust the scattering radii along the cliff.

In the full render above, `full.png` is the unlit colour texture and `preview.png` shows the brushwork under light. Compare the deposited paint in `relief.png` with the height assigned to each pigment in `maps/height.png`.
