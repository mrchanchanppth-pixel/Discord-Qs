<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import MainLayout from './components/MainLayout.vue';
import { Pages, useGlobalState } from './composables/app-state';
import HomeView from './pages/HomeView.vue';
import PlayStationView from './pages/PlayStationView.vue';
import Playground from './pages/Playground.vue';
import BusyGameView from './pages/BusyGameView.vue';

const appState = useGlobalState();
const { page } = appState;

const showSplash = ref(true);
const splashProgress = ref(8);
let rafId: number | null = null;
let finishTimeoutId: ReturnType<typeof setTimeout> | null = null;

const splashStageLabel = computed(() => {
  if (splashProgress.value < 45) return 'Initializing presence engine...';
  if (splashProgress.value < 88) return 'Loading Discord game catalog...';
  return 'Ready';
});

onMounted(() => {
  const prefersReducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

  const durationMs = prefersReducedMotion ? 500 : 1750;
  const startTime = performance.now();

  const tick = (now: number) => {
    const elapsed = now - startTime;
    const t = Math.min(1, elapsed / durationMs);
    // Smooth cubic ease-out curve from 8% -> 100%
    const eased = 1 - Math.pow(1 - t, 3);
    splashProgress.value = Math.round(8 + eased * 92);

    if (t < 1) {
      rafId = requestAnimationFrame(tick);
    } else {
      splashProgress.value = 100;
      finishTimeoutId = setTimeout(() => {
        showSplash.value = false;
      }, 160);
    }
  };

  rafId = requestAnimationFrame(tick);
});

onUnmounted(() => {
  if (rafId !== null) cancelAnimationFrame(rafId);
  if (finishTimeoutId !== null) clearTimeout(finishTimeoutId);
});
</script>

<template>
  <!-- Startup Splash / Loading Screen -->
  <Transition
    leave-active-class="transition duration-350 ease-out"
    leave-from-class="opacity-100 scale-100"
    leave-to-class="opacity-0 scale-[1.015]"
  >
    <div
      v-if="showSplash"
      role="status"
      aria-live="polite"
      aria-label="Loading DC Quest"
      class="fixed inset-0 z-50 flex flex-col items-center justify-center overflow-hidden bg-[#090B10] px-6 text-[#F2F3F5] select-none"
    >
      <!-- Ambient Celestial Glow Backdrop -->
      <div
        aria-hidden="true"
        class="pointer-events-none absolute h-80 w-80 rounded-full opacity-55 blur-3xl splash-halo"
      />

      <!-- Centered Custom Logo with Subtle Pulse Ring -->
      <div class="relative flex items-center justify-center">
        <span
          aria-hidden="true"
          class="absolute -inset-2.5 rounded-[28px] opacity-60 blur-md splash-ring"
        />
        <img
          src="/logo.svg"
          alt="DC Quest Logo"
          class="relative h-28 w-28 rounded-[24px] shadow-2xl ring-1 ring-white/15 splash-logo"
        />
      </div>

      <!-- Brand Title & Live Initialization Stage -->
      <h1 class="mt-5 text-xl font-semibold tracking-tight text-white">
        DC Quest
      </h1>
      <p class="mt-1.5 text-xs font-medium text-[#949BA4]">
        {{ splashStageLabel }}
      </p>

      <!-- Smooth Gradient Progress Bar -->
      <div
        class="mt-5 h-1.5 w-52 overflow-hidden rounded-full bg-white/10 ring-1 ring-inset ring-white/5"
      >
        <div
          class="h-full rounded-full transition-[width] duration-75 ease-out splash-bar"
          :style="{ width: `${splashProgress}%` }"
        />
      </div>
    </div>
  </Transition>

  <MainLayout>
    <HomeView v-show="page === Pages.HOME" />
    <PlayStationView v-show="page === Pages.PLAYSTATION" />
    <Playground v-show="page === Pages.PLAYGROUND" />
    <BusyGameView v-show="page === Pages.BUSY_GAME" />
  </MainLayout>
</template>

<style>
/* Global styles are managed by Tailwind CSS */
.splash-halo {
  background: radial-gradient(
    circle at 38% 42%,
    rgba(56, 189, 248, 0.28) 0%,
    rgba(88, 101, 242, 0.22) 45%,
    rgba(245, 196, 105, 0.18) 78%,
    transparent 100%
  );
  animation: dcSplashPulse 2.4s ease-in-out infinite;
}

.splash-ring {
  background: linear-gradient(135deg, rgba(56, 189, 248, 0.55), rgba(245, 196, 105, 0.5));
  animation: dcSplashPulse 2.1s ease-in-out infinite;
}

.splash-logo {
  animation: dcSplashFloat 2.4s ease-in-out infinite;
}

.splash-bar {
  background: linear-gradient(90deg, #38bdf8 0%, #5865f2 52%, #f5c469 100%);
  box-shadow: 0 0 12px rgba(56, 189, 248, 0.45);
}

@keyframes dcSplashPulse {
  0%,
  100% {
    opacity: 0.45;
    transform: scale(0.97);
  }
  50% {
    opacity: 0.85;
    transform: scale(1.04);
  }
}

@keyframes dcSplashFloat {
  0%,
  100% {
    transform: translateY(0);
  }
  50% {
    transform: translateY(-3px);
  }
}

@media (prefers-reduced-motion: reduce) {
  .splash-halo,
  .splash-ring,
  .splash-logo {
    animation: none;
  }
}
</style>
