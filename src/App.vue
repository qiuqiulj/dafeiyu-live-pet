<script setup lang="ts">
import { detectViewMode } from './core/bridge';
import PetStage from './components/PetStage.vue';
import SettingsPanel from './components/SettingsPanel.vue';

const viewMode = detectViewMode();
</script>

<template>
  <SettingsPanel v-if="viewMode === 'settings'" />
  <PetStage
    v-else
    :is-obs="viewMode === 'obs' || viewMode === 'capture'"
    :is-capture="viewMode === 'capture'"
  />
</template>
