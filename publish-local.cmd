@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "CARGO_TARGET_DIR=%CD%\target"
cargo build --release --locked || goto failed
copy /b /y "target\release\lazer.exe" "..\Lazer.exe" >nul || goto failed
fc /b "target\release\lazer.exe" "..\Lazer.exe" >nul || goto failed
echo Verified ..\Lazer.exe
popd
exit /b 0
:failed
echo Could not publish Lazer. Close any running copy before updating.
popd
exit /b 1
