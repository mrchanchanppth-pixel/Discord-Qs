<script setup lang="ts">
import MainLayout from './components/MainLayout.vue';
import { Pages, useGlobalState } from './composables/app-state';
import HomeView from './pages/HomeView.vue';
import PlayStationView from './pages/PlayStationView.vue';
import Playground from './pages/Playground.vue';

const appState = useGlobalState();
const { page } = appState;
</script>

<template>
  <MainLayout>
    <HomeView v-show="page === Pages.HOME" />
    <PlayStationView v-show="page === Pages.PLAYSTATION" />
    <Playground v-show="page === Pages.PLAYGROUND" />
  </MainLayout>
</template>

<style>
/* Global styles are managed by Tailwind CSS */
</style>
