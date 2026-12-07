# kotlinx.serialization: Serializer der Modellklassen behalten
-keepattributes *Annotation*, InnerClasses
-keepclassmembers @kotlinx.serialization.Serializable class de.comanu.aicockpit.** {
    *** Companion;
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class de.comanu.aicockpit.**$$serializer { *; }
-dontwarn com.google.errorprone.annotations.**
