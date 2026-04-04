# CORRUPT VST3 — Build Instructions

## Prerequisites

- Visual Studio 2022 Build Tools (installed at `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\`)
- JUCE 8.0.12 (at `C:\Prathamesh\juce-8.0.12-windows\JUCE`)

## MSBuild Path

```
C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe
```

## Build Commands (PowerShell)

### Release (for Ableton / distribution)

```powershell
$msbuild = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe"

# Step 1: Build SharedCode
& $msbuild "C:\Prathamesh\Codes\corrupt_vst\corrupt\Builds\VisualStudio2022\corrupt_SharedCode.vcxproj" /p:Configuration=Release /p:Platform=x64 /m

# Step 2: Build VST3
& $msbuild "C:\Prathamesh\Codes\corrupt_vst\corrupt\Builds\VisualStudio2022\corrupt_VST3.vcxproj" /p:Configuration=Release /p:Platform=x64 /m
```

### Debug

```powershell
$msbuild = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe"

# Step 1: Build SharedCode
& $msbuild "C:\Prathamesh\Codes\corrupt_vst\corrupt\Builds\VisualStudio2022\corrupt_SharedCode.vcxproj" /p:Configuration=Debug /p:Platform=x64 /m

# Step 2: Build VST3
& $msbuild "C:\Prathamesh\Codes\corrupt_vst\corrupt\Builds\VisualStudio2022\corrupt_VST3.vcxproj" /p:Configuration=Debug /p:Platform=x64 /m
```

## Install to Ableton

```powershell
Copy-Item -Force "C:\Prathamesh\Codes\corrupt_vst\corrupt\Builds\VisualStudio2022\x64\Release\VST3\corrupt.vst3\Contents\x86_64-win\corrupt.vst3" "C:\Prathamesh\Ableton\plugins\corrupt.vst3\Contents\x86_64-win\corrupt.vst3"
```

> Close Ableton before copying. After copying, reopen Ableton and click **Rescan Plug-Ins** in Preferences > Plug-Ins.

## Output Locations

| Config  | VST3 Bundle |
|---------|-------------|
| Release | `corrupt\Builds\VisualStudio2022\x64\Release\VST3\corrupt.vst3\` |
| Debug   | `corrupt\Builds\VisualStudio2022\x64\Debug\VST3\corrupt.vst3\` |

## Notes

- Always build SharedCode **before** VST3 (it produces `corrupt.lib` that VST3 links against).
- Release uses static runtime (`/MT`) — no MSVC redistributable needed.
- Debug uses dynamic debug runtime (`/MDd`) — only works on machines with VS installed.
- The "32-bit toolchain" warning during VST3 build is harmless — the output binary is x64.
