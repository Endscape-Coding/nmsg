package com.nmsg.app.core

/**
 * Хранилище токенов сессии. Реализация передаётся в Rust через JNI, поэтому
 * имена и сигнатуры методов фиксированы (см. core/jni/src/lib.rs).
 */
interface TokenStore {
    fun get(key: String): String?
    fun put(key: String, value: String)
    fun remove(key: String)
}
