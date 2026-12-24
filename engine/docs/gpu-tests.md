# Hardware GPU tests on Windows

The host renderer requires Shader Model 6.6 and enhanced barriers. The
application exports the Agility SDK version and path, while Cargo's unit test
executable does not do so by default. To test with the application's SDK,
run the following from the source directory in PowerShell.

```powershell
$env:GBTHEFLASH_TEST_AGILITY = '1'
try {
    cargo test -p gbtheflash-gpu --lib host::diagnose_host_device_selection -- --ignored --exact --nocapture
} finally {
    Remove-Item Env:GBTHEFLASH_TEST_AGILITY
}
```

Keep the variable set for other GPU test commands. Run tests that require an
isolated process individually with `--ignored --exact --test-threads=1`.
Some tests also require private fixtures or particular GPU features.

The detile byte comparison runs without the D3D12 debug layer. The separate
`detile_gpu::tests::gpu_detile_with_debug_layer` test requires Graphics Tools
and checks D3D12 debug messages as well. Run it alone in a fresh process.
The application-local SDK files alone may be insufficient for the debug layer,
as described in the [DirectX specification](https://microsoft.github.io/DirectX-Specs/d3d/D3D12Redistributable.html#d3d12-debug-layer).

The opt-in build uses the application's SDK exports and copies the two SDK
files from `../bin/D3D12` to the Cargo profile's `deps/D3D12` directory.
Existing files with different contents cause the build to stop. Move those
files aside explicitly if you intend to replace them. Normal builds do not
enable these exports or stage the SDK.
