# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile

# Glance pulls in WorkManager 2.7.1, whose Room 2.2.5 keeps RoomDatabase subclasses but not their
# no-arg constructors. R8 full mode then removes WorkDatabase_Impl's constructor, and the release
# app crashes at startup ("Failed to create an instance of androidx.work.impl.WorkDatabase").
# Newer Room versions ship this rule themselves.
-keep class * extends androidx.room.RoomDatabase {
    <init>();
}
