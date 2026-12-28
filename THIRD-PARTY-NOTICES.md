# Third-party notices

## goxlr-utility

The GoXLR USB command layout in `src/goxlr.rs` follows the open-source
[goxlr-utility](https://github.com/GoXLR-on-Linux/goxlr-utility) project, used under its MIT licence:

```
MIT License

Copyright (c) 2022 - 2024 Craig McLure, Nathan Adams

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Music Tribe

goxlr-utility carries the following notice for the GoXLR protocol information it contains:

```
Copyright 2022 Music Tribe Brands CA Ltd.

This code and documentation contain information and intellectual property that is owned by MUSIC TRIBE. Permission is hereby granted to any person obtaining a copy of this software and associated documentation files to use the information without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and to permit persons to whom the software and documentation is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## Signalsmith Stretch and Signalsmith Linear

The voice changer uses Signalsmith Stretch and Signalsmith Linear (MIT). Their licences are kept next to the
code in `native/signalsmith-stretch/LICENSE.txt` and `native/signalsmith-linear/LICENSE.txt`.

## 3mooret-EAX

The strength curve of the silver echo (`levels` in `src/silver.rs`) follows
[3mooret-EAX](https://github.com/3mooret/3mooret-EAX), used under its MIT licence:

```
MIT License

Copyright (c) 2026 Freemasonry

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## RNNoise

"Only my voice" (`src/solo.rs`) tells speech from noise with
[RNNoise](https://github.com/xiph/rnnoise) 0.2 by Xiph.Org, Mozilla, Jean-Marc
Valin and others, used under its BSD 3-Clause licence. The sources are in
`native/rnnoise`, with one small change in `denoise.c`
(`rnnoise_model_from_buffer` clears the model's file pointer), and the network's
weights are packed in `native/rnnoise/model.bin`. The licence is kept beside the
code in `native/rnnoise/COPYING`.

## DeepFilterNet

What sounds together with the voice (keys, claps, knocks) is taken out by
[DeepFilterNet3](https://github.com/Rikorose/DeepFilterNet) by Hendrik Schröter, used under its MIT licence. The
real-time part of its library is in `native/deepfilter`, and the network's weights are in
`native/deepfilter/model.tar.gz`. The licence is kept beside the code in `native/deepfilter/LICENSE-MIT`. It runs on
[tract](https://github.com/sonos/tract) (MIT or Apache 2.0). Everything runs on the person's own PC.

## Slider figures

The pictures in `ui/fig` were drawn with [Animagine XL 4.0](https://huggingface.co/cagliostrolab/animagine-xl-4.0)
(CreativeML Open RAIL++-M licence). They are fan art: the known characters belong to their owners, are not
covered by this project's MIT licence, and their owners have no part in this app.
