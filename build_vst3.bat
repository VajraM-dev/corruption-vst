@echo off
"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe" "C:\Prathamesh\Codes\corrupt_vst\corrupt\Builds\VisualStudio2022\corrupt_VST3.vcxproj" /p:Configuration=Debug /p:Platform=x64 /nologo /verbosity:minimal > "C:\Prathamesh\Codes\corrupt_vst\build_output.txt" 2>&1
echo EXIT_CODE=%ERRORLEVEL% >> "C:\Prathamesh\Codes\corrupt_vst\build_output.txt"
