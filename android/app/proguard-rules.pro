# The Rust core is called through JNA, which finds classes by their names.
-keep class com.sun.jna.** { *; }
-keep class uniffi.flare_core.** { *; }
# JNA also has code for desktop windows. Android does not have those classes.
-dontwarn java.awt.**
