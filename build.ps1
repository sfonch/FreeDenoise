$ErrorActionPreference = 'Stop'
$env:RUSTFLAGS='-Zcrate-attr=feature(cfg_select)'
cargo +nightly test --locked --release
if ($LASTEXITCODE) {throw "Tests failed"}
cargo +nightly build --locked --release
if ($LASTEXITCODE) {throw "Build failed"}
$folder='dist/FreeDenoise.vst3/Contents/x86_64-win'
New-Item -ItemType Directory -Force -Path $folder | Out-Null
Copy-Item target/release/freedenoise.dll "$folder/FreeDenoise.vst3"
Compress-Archive -Path dist/FreeDenoise.vst3,README.md,docs,RustFFT-LICENSE.txt -DestinationPath dist/FreeDenoise-Windows-x64.zip -Force
