#pragma once

#include <atomic>
#include <chrono>
#include <cstdint>

// DXGI queries are expensive under rapid allocation and destruction. The
// allocator still accounts for its own block changes between samples.
class GBTheFlashBudgetGate {
    static constexpr std::uint64_t interval_ms = 16;
    std::atomic<std::uint64_t> next_ms{0};
    std::atomic_flag busy = ATOMIC_FLAG_INIT;

public:
    static std::uint64_t now_ms() noexcept {
        return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(
            std::chrono::steady_clock::now().time_since_epoch()).count());
    }

    bool begin(std::uint64_t now) noexcept {
        if (now < next_ms.load(std::memory_order_acquire) ||
            busy.test_and_set(std::memory_order_acquire)) return false;
        // A previous reader may have completed between the first load and
        // acquisition of the flag.
        if (now < next_ms.load(std::memory_order_relaxed)) {
            busy.clear(std::memory_order_release);
            return false;
        }
        return true;
    }

    void finish(std::uint64_t now) noexcept {
        next_ms.store(now + interval_ms, std::memory_order_release);
        busy.clear(std::memory_order_release);
    }
};
