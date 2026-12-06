@echo off
rem Runs a loopcut command from cmd or PowerShell and waits for it, so the output comes before
rem the next prompt and the exit code is set. loopcut.exe is a window program, which a shell
rem does not wait for when it is started directly.
"%~dp0loopcut.exe" %*
exit /b %errorlevel%
