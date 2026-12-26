# FreeDenoise

An adaptive mono and stereo noise suppressor for Windows x64 VST3 hosts. Designed for monitoring a microphone while recording.

**[Download FreeDenoise for Windows x64](https://github.com/sfonch/FreeDenoise/releases/latest/download/FreeDenoise-Windows-x64.zip)** · [All releases](https://github.com/sfonch/FreeDenoise/releases)

![FreeDenoise controls and level meters](docs/freedenoise.png)

## Install

Close your DAW and extract the ZIP. Copy the entire **FreeDenoise.vst3** folder into `C:\Program Files\Common Files\VST3`. Rescan effects and insert FreeDenoise before gain, compression and reverb. In FL Studio, use **Options → Manage plugins → Find installed plugins**.

## Dial it in

Start with **Reduction** at 15 dB and **Sensitivity** at 50%. Let the plugin hear a couple seconds of room tone, then speak normally. There is no capture step.

- **Reduction** controls the strength of suppression in frequency bands classified as noise. Set it to zero to hear the original signal.
- **Sensitivity** controls how readily a band is treated as noise. Raise it for steady hiss. Lower it if consonants sound dull.
- Drag either slider or click its number to type. Double-click the slider track to reset it.

The meters show input and output RMS levels. They include the voice, so a small difference during speech is normal.

## Latency and limits

The plugin reports zero samples of latency. It processes each incoming sample with a causal FIR filter. A rolling spectral estimate of past samples updates the minimum-phase coefficients without buffering future audio. The filter can change phase and takes time to adapt to new sounds. Audio drivers, host buffers and other effects still contribute to monitoring latency.

Best suited to steady background noise. It cannot reliably separate another voice, keyboard clicks or room echo. Aggressive settings can color the voice.

## Build

Use Rust nightly and the MSVC toolchain for Windows x64. Run `./build.ps1` in PowerShell to test and package the plugin under `dist/`.
