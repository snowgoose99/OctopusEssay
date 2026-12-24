# ProGuard rules for Novel Writer (Tauri 2 Android)
-keep class app.tauri.** { *; }
-keep class com.personal.novelwriter.** { *; }
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
-dontwarn android.webkit.**
