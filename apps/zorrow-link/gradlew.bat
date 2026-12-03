@if "%DEBUG%" == "" @echo off
rem Wrapper for Gradle on Windows.
set APP_HOME=%~dp0
java -Xmx64m -Xms64m ^
  -Dorg.gradle.appname=zorrow-link ^
  -classpath "%APP_HOME%gradle\wrapper\gradle-wrapper.jar" ^
  org.gradle.wrapper.GradleWrapperMain %*
