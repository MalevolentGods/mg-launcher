@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "CARGO_HOME=%CD%\tools\cargo"
set "RUSTUP_HOME=%CD%\tools\rustup"
set "PATH=%CD%\tools\node-v24.23.0-win-x64;%CARGO_HOME%\bin;%PATH%"
set "npm_config_cache=%CD%\tools\npm-cache"
call "%ProgramFiles%\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" || exit /b 1
set "CARGO_NET_OFFLINE=true"
set "npm_config_offline=true"
if "%~1"=="--rehearse" (
  call npm run test:usability:rehearse
  exit /b
)
if not "%~1"=="" exit /b 2
call npm run test:usability
if errorlevel 1 pause
