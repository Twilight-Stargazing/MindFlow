@echo off
setlocal
cd /d "%~dp0"
set /p VERSION=<version.txt
echo === MindFlow %VERSION% ===

rem --- 1. build loi Rust (wry + tao) ---
if not exist app.ico (
  echo Khong thay app.ico.
  goto :fail
)
pushd rust
rem -j 2: gioi han job song song de khong het RAM khi build (aws-lc-rs rat nang)
cargo build --release -j 2 || (popd & goto :fail)
popd

rem --- 2. gom file: exe + ui/ + app.ico + version.txt vao dist ---
if exist dist rmdir /s /q dist
mkdir dist || goto :fail
copy /y "rust\target\release\mindflow.exe" "dist\MindFlow.exe" >nul || goto :fail
xcopy /e /i /q /y ui "dist\ui" >nul || goto :fail
copy /y app.ico "dist\app.ico" >nul || goto :fail
copy /y version.txt "dist\version.txt" >nul || goto :fail

rem --- 3. bo cai bang Inno Setup (tu dong tim ISCC.exe) ---
set ISCC=
if exist "D:\file\Inno Setup 7\ISCC.exe" set "ISCC=D:\file\Inno Setup 7\ISCC.exe"
if not defined ISCC if exist "%ProgramFiles(x86)%\Inno Setup 7\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 7\ISCC.exe"
if not defined ISCC if exist "%ProgramFiles%\Inno Setup 7\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 7\ISCC.exe"
if not defined ISCC if exist "%LocalAppData%\Programs\Inno Setup 7\ISCC.exe" set "ISCC=%LocalAppData%\Programs\Inno Setup 7\ISCC.exe"
if not defined ISCC for /f "delims=" %%I in ('where iscc 2^>nul') do set "ISCC=%%I"
if not defined ISCC (
  echo Khong tim thay ISCC.exe - chi tao file exe, bo qua bo cai.
  goto :done
)
"%ISCC%" /Qp /DAppVersion=%VERSION% installer.iss || goto :fail

rem --- 4. Ghi latest.json (version + url + sha256) tu bo cai vua build ---
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\write-latest.ps1" -Version "%VERSION%" || goto :fail

:done
echo.
echo Xong. Trong thu muc dist:
dir /b dist
pause
exit /b 0

:fail
echo.
echo LOI - xem thong bao phia tren.
pause
exit /b 1
