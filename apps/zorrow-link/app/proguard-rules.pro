# Keep Shizuku binder types
-keep class rikka.shizuku.** { *; }
-dontwarn rikka.shizuku.**

# Keep NanoHTTPD server handlers
-keep class fi.iki.elonen.** { *; }
-dontwarn fi.iki.elonen.**

# Keep org.json (used extensively)
-keep class org.json.** { *; }

# Keep ZXing QR writer
-keep class com.google.zxing.** { *; }
-dontwarn com.google.zxing.**

# Keep AppDependencies fields (referenced by tools via reflection-free static access)
-keepclassmembers class com.zelvior.zorrowlink.AppDependencies { *; }

# Shizuku instantiates the user service by its component name.
-keep class com.zelvior.zorrowlink.shizuku.ShellUserService { public <init>(); *; }
