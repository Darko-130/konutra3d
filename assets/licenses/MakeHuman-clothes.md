# Origin of hair, clothes, shoes, eyebrows and eyelashes

`assets/wardrobe.bin` and `assets/garments/*.png` are made from the hair and
clothes that MakeHuman 1.1.1 comes with. They were taken from the Debian/Ubuntu
package `makehuman-data` 1.1.1-1:
<http://archive.ubuntu.com/ubuntu/pool/universe/m/makehuman/makehuman-data_1.1.1-1_all.deb>

The files in that package from 2016 still name the AGPL version 3 as their
licence. MakeHuman has since released its bundled assets, including clothes, hair
and their textures, under CC0 1.0. This is stated in `LICENSE.md` of
<https://github.com/makehumancommunity/makehuman>, commit
`a8bc2d54ff0ac92e78ff71431b1023eda42bf482`. Konutra3D uses them under CC0 1.0; the
text is in `MakeHuman-CC0-1.0.md`.

Changes: suits were split into single garments, textures were turned into
neutral grey ones of 512 × 512 pixels, and skin hidden below the garments was
recalculated.
