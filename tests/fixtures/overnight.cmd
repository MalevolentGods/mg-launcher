@echo off
setlocal
set "MG_FIXTURE_PAIR=%~1"
set "CARGO_HOME=%CD%\tools\cargo"
set "RUSTUP_HOME=%CD%\tools\rustup"
set "PATH=%CD%\tools\node-v24.23.0-win-x64;%CARGO_HOME%\bin;%PATH%"
set "npm_config_cache=%CD%\tools\npm-cache"
call "%ProgramFiles%\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" || exit /b 1
call npm run test:regression >overnight.log 2>&1
exit /b %errorlevel%
