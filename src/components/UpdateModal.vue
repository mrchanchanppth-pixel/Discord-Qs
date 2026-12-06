<script setup lang="ts">
import { computed, watch } from 'vue';
import { onKeyStroke } from '@vueuse/core';
import { useUpdateChecker } from '@/composables/use-update-checker';

const {
  updateInfo,
  isUpdateModalOpen,
  closeUpdateModal,
  openLatestReleasePage,
} = useUpdateChecker();

onKeyStroke('Escape', (e) => {
  if (isUpdateModalOpen.value) {
    e.preventDefault();
    closeUpdateModal();
  }
});

watch(isUpdateModalOpen, (open) => {
  if (typeof document !== 'undefined') {
    document.body.style.overflow = open ? 'hidden' : '';
  }
});

interface InlineSegment {
  kind: 'text' | 'bold' | 'code';
  value: string;
}

interface ParsedNoteLine {
  type: 'heading' | 'bullet' | 'paragraph';
  segments: InlineSegment[];
}

function tokenizeInline(line: string): InlineSegment[] {
  const segments: InlineSegment[] = [];
  const pattern = /(\*\*[^*]+\*\*|`[^`]+`)/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;

  while ((match = pattern.exec(line)) !== null) {
    if (match.index > lastIndex) {
      segments.push({ kind: 'text', value: line.slice(lastIndex, match.index) });
    }
    const token = match[0];
    if (token.startsWith('**') && token.endsWith('**')) {
      segments.push({ kind: 'bold', value: token.slice(2, -2) });
    } else if (token.startsWith('`') && token.endsWith('`')) {
      segments.push({ kind: 'code', value: token.slice(1, -1) });
    } else {
      segments.push({ kind: 'text', value: token });
    }
    lastIndex = pattern.lastIndex;
  }

  if (lastIndex < line.length) {
    segments.push({ kind: 'text', value: line.slice(lastIndex) });
  }

  return segments.length > 0 ? segments : [{ kind: 'text', value: line }];
}

const parsedReleaseNotes = computed<ParsedNoteLine[]>(() => {
  const raw = updateInfo.value.release_notes?.trim();
  if (!raw) {
    return [
      {
        type: 'paragraph',
        segments: [
          {
            kind: 'text',
            value: 'A newer build with bug fixes and improvements is ready to download from GitHub Releases.',
          },
        ],
      },
    ];
  }

  const lines: ParsedNoteLine[] = [];
  for (const rawLine of raw.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (!trimmed) continue;

    if (/^#{1,4}\s+/.test(trimmed)) {
      lines.push({
        type: 'heading',
        segments: tokenizeInline(trimmed.replace(/^#{1,4}\s+/, '')),
      });
    } else if (/^[-*]\s+/.test(trimmed)) {
      lines.push({
        type: 'bullet',
        segments: tokenizeInline(trimmed.replace(/^[-*]\s+/, '')),
      });
    } else {
      lines.push({
        type: 'paragraph',
        segments: tokenizeInline(trimmed),
      });
    }
  }

  return lines;
});

const formattedPublishedDate = computed(() => {
  if (!updateInfo.value.published_at) return null;
  const parsed = new Date(updateInfo.value.published_at);
  if (Number.isNaN(parsed.getTime())) return null;
  return parsed.toLocaleDateString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
});

async function handleDownloadClick() {
  await openLatestReleasePage();
  closeUpdateModal();
}
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="opacity-0"
      enter-to-class="opacity-100"
      leave-active-class="transition duration-120 ease-in"
      leave-from-class="opacity-100"
      leave-to-class="opacity-0"
    >
      <div
        v-if="isUpdateModalOpen && updateInfo.update_available"
        class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/65 backdrop-blur-xs p-4"
        @click.self="closeUpdateModal()"
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="update-modal-title"
          class="w-full max-w-md rounded-xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 shadow-xl overflow-hidden"
        >
          <!-- Header -->
          <div class="flex items-start justify-between gap-3 px-5 py-4 border-b border-slate-200/80 dark:border-slate-800">
            <div>
              <div class="flex items-center gap-2">
                <h2 id="update-modal-title" class="text-base font-semibold text-slate-900 dark:text-slate-100">
                  Update Available
                </h2>
                <span class="inline-flex items-center rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 ring-1 ring-inset ring-emerald-500/30 px-2 py-0.5 text-xs font-semibold font-mono">
                  {{ updateInfo.latest_tag }}
                </span>
              </div>
              <p class="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                Installed: <span class="font-mono">v{{ updateInfo.current_version }}</span>
                <template v-if="formattedPublishedDate">
                  · Released {{ formattedPublishedDate }}
                </template>
              </p>
            </div>

            <button
              type="button"
              aria-label="Close update dialog"
              class="rounded-lg p-1.5 text-slate-400 hover:text-slate-700 hover:bg-slate-100 dark:hover:text-slate-200 dark:hover:bg-slate-800 transition-colors"
              @click="closeUpdateModal()"
            >
              <svg class="h-4 w-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                <path
                  d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z"
                />
              </svg>
            </button>
          </div>

          <!-- Release Notes Body -->
          <div class="px-5 py-4 space-y-3">
            <div v-if="updateInfo.release_name" class="text-sm font-semibold text-slate-800 dark:text-slate-200">
              {{ updateInfo.release_name }}
            </div>

            <div class="max-h-60 overflow-y-auto rounded-lg border border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/50 p-3.5 space-y-2 text-xs leading-relaxed text-slate-700 dark:text-slate-300">
              <template v-for="(line, idx) in parsedReleaseNotes" :key="idx">
                <h3
                  v-if="line.type === 'heading'"
                  class="text-xs font-semibold text-slate-900 dark:text-slate-100 pt-1 first:pt-0"
                >
                  <template v-for="(seg, sIdx) in line.segments" :key="sIdx">
                    <strong v-if="seg.kind === 'bold'" class="font-semibold">{{ seg.value }}</strong>
                    <code v-else-if="seg.kind === 'code'" class="font-mono text-[11px] rounded bg-slate-200/80 dark:bg-slate-800 px-1 py-0.5">{{ seg.value }}</code>
                    <span v-else>{{ seg.value }}</span>
                  </template>
                </h3>

                <div v-else-if="line.type === 'bullet'" class="flex items-start gap-2 pl-1">
                  <span class="text-emerald-500 mt-0.5 select-none">•</span>
                  <div class="min-w-0 flex-1 break-words">
                    <template v-for="(seg, sIdx) in line.segments" :key="sIdx">
                      <strong v-if="seg.kind === 'bold'" class="font-semibold text-slate-900 dark:text-slate-100">{{ seg.value }}</strong>
                      <code v-else-if="seg.kind === 'code'" class="font-mono text-[11px] rounded bg-slate-200/80 dark:bg-slate-800 px-1 py-0.5 text-slate-800 dark:text-slate-200">{{ seg.value }}</code>
                      <span v-else>{{ seg.value }}</span>
                    </template>
                  </div>
                </div>

                <p v-else class="break-words">
                  <template v-for="(seg, sIdx) in line.segments" :key="sIdx">
                    <strong v-if="seg.kind === 'bold'" class="font-semibold text-slate-900 dark:text-slate-100">{{ seg.value }}</strong>
                    <code v-else-if="seg.kind === 'code'" class="font-mono text-[11px] rounded bg-slate-200/80 dark:bg-slate-800 px-1 py-0.5 text-slate-800 dark:text-slate-200">{{ seg.value }}</code>
                    <span v-else>{{ seg.value }}</span>
                  </template>
                </p>
              </template>
            </div>
          </div>

          <!-- Footer Actions -->
          <div class="flex items-center justify-end gap-2 px-5 py-3.5 border-t border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-900/80">
            <button
              type="button"
              class="rounded-lg px-3 py-1.5 text-xs font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:text-slate-200 dark:hover:bg-slate-800 transition-colors"
              @click="closeUpdateModal()"
            >
              Later
            </button>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 px-3.5 py-1.5 text-xs font-semibold text-white shadow-2xs transition-colors"
              @click="handleDownloadClick()"
            >
              <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                <path
                  d="M10.75 2.75a.75.75 0 00-1.5 0v8.614L6.295 8.235a.75.75 0 10-1.09 1.03l4.25 4.5a.75.75 0 001.09 0l4.25-4.5a.75.75 0 00-1.09-1.03l-2.955 3.129V2.75z"
                />
                <path
                  d="M3.5 12.75a.75.75 0 00-1.5 0v2.5A2.75 2.75 0 004.75 18h10.5A2.75 2.75 0 0018 15.25v-2.5a.75.75 0 00-1.5 0v2.5c0 .69-.56 1.25-1.25 1.25H4.75c-.69 0-1.25-.56-1.25-1.25v-2.5z"
                />
              </svg>
              <span>Download Latest (.zip)</span>
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>
