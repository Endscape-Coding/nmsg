-keep class com.nmsg.app.core.NativeCore { *; }
-keep class com.nmsg.app.core.CoreException { *; }

-keep class com.nmsg.app.core.TokenStore { *; }
-keep class com.nmsg.app.core.EncryptedTokenStore { *; }

-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
