# The UniFFI bindings reach the Rust library through JNA reflection.
-keep class com.sun.jna.** { *; }
-keep class org.gpkvt.mediacccplayer.core.** { *; }
-dontwarn java.awt.**
