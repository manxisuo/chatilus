<script setup lang="ts">
import { computed, reactive, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { save } from "@tauri-apps/plugin-dialog";
import { ElMessage, type InputInstance } from "element-plus";
import en from "element-plus/es/locale/lang/en";
import zhCn from "element-plus/es/locale/lang/zh-cn";
import ReadingSettings from "./components/ReadingSettings.vue";
import PalettePicker from "./components/PalettePicker.vue";
import { Expand, Fold, Filter, ChatLineRound, Clock, Picture, Search, Upload, More } from "@element-plus/icons-vue";
import ConversationList from "./components/ConversationList.vue";
import ConversationInfo from "./components/ConversationInfo.vue";
import ImageGallery from "./components/ImageGallery.vue";
import SourcePicker from "./components/SourcePicker.vue";
import WindowControls from "./components/WindowControls.vue";
import MessageView from "./components/MessageView.vue";
import TimelineView from "./components/TimelineView.vue";
import TagDialog from "./components/TagDialog.vue";
import ImportReportDialog from "./components/ImportReportDialog.vue";
import ImportWizardDialog from "./components/ImportWizardDialog.vue";
import PrivacyDataDialog from "./components/PrivacyDataDialog.vue";
import {
  createTag,
  deleteTag,
  exportConversationMarkdown,
  getMessages,
  getConversation,
  getStats,
  listConversations,
  listStarredMessages,
  listTags,
  searchMessages,
  setConversationStarred,
  setConversationTags,
  setMessageStarred,
} from "./api";
import type {
  ConversationSummary,
  DatabaseStats,
  SearchHit,
  TagView,
} from "./types";
import { KNOWN_DATA_SOURCES, sourceLabel, sourceTagType } from "./utils/dataSource";
import { useImportFlow } from "./composables/useImportFlow";
import { useAppearanceMenu } from "./composables/useAppearanceMenu";
import { installDesktopBehaviors } from "./composables/useKeyboardShortcuts";
import { useLayoutBreakpoints } from "./composables/useLayoutBreakpoints";
import { LAYOUT_WIDTHS } from "./utils/layout";
import {
  type AppLocale,
  formatDateTime,
} from "./utils/locale";

const { t, locale } = useI18n();

const elementLocale = computed(() => (locale.value === "zh-CN" ? zhCn : en));

const conversations = ref<ConversationSummary[]>([]);
const messages = ref<Awaited<ReturnType<typeof getMessages>>>([]);
const searchHits = ref<SearchHit[]>([]);
const starredMessageHits = ref<SearchHit[]>([]);
const starredMessagesLoading = ref(false);
const tags = ref<TagView[]>([]);
const activeId = ref<string | null>(null);
const fetchedConversation = ref<ConversationSummary | null>(null);
const listLoading = ref(false);
const messageLoading = ref(false);
const exporting = ref(false);
const stats = ref<DatabaseStats | null>(null);
const listQuery = ref("");
const searchQuery = ref("");
const searchMode = ref(false);
const searchLoading = ref(false);
const searchError = ref("");
let searchRequest = 0;
let listRequest = 0;
let starredRequest = 0;
let filterTimer: ReturnType<typeof setTimeout> | undefined;
const activeSearchHitId = ref<string | null>(null);
const highlightedImage = ref<string | null>(null);
const starredOnly = ref(false);
const starredMessagesMode = ref(false);
const filterHasImages = ref(false);
const filterHasCode = ref(false);
const filterHasAttachments = ref(false);
const filterTagId = ref<number | null>(null);
const filterSource = ref<string | null>(null);
const tagDialogVisible = ref(false);
const viewMode = ref<"chats" | "timeline" | "images">("chats");
const galleryMonth = ref<string | null>(null);
const galleryConversationId = ref<string | null>(null);
const { showRightPanel, compactLeftPanel, width } = useLayoutBreakpoints();
const sidebarHidden = ref(localStorage.getItem("chatilus-hide-list") === "1");
const infoHidden = ref(localStorage.getItem("chatilus-hide-info") === "1");
const showInspector = computed(() => showRightPanel.value && !infoHidden.value);
const preferredWidth = ref(Number(localStorage.getItem("chatilus-list-width")) || 0);
const maxListWidth = computed(() => Math.max(210, Math.min(440,
  width.value - (showInspector.value ? LAYOUT_WIDTHS.insight : 0) - 620)));
const sidebarWidth = computed(() => Math.min(maxListWidth.value, Math.max(210,
  preferredWidth.value || (compactLeftPanel.value ? LAYOUT_WIDTHS.sidebarCompact : LAYOUT_WIDTHS.sidebar))));
const dragging = ref(false);
let dragOffset = 0;
function resizeSidebar(value: number) {
  preferredWidth.value = value ? Math.min(maxListWidth.value, Math.max(210, value)) : 0;
}
function startResize(event: PointerEvent) {
  if (event.button !== 0) return;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  dragOffset = event.clientX - sidebarWidth.value;
  dragging.value = true;
}
watch(sidebarHidden, value => localStorage.setItem("chatilus-hide-list", value ? "1" : "0"));
watch(infoHidden, value => localStorage.setItem("chatilus-hide-info", value ? "1" : "0"));
watch([preferredWidth, dragging], ([value, moving]) => {
  if (!moving) localStorage.setItem("chatilus-list-width", String(value));
});
const timelineSource = ref<string | null>(null);
const gallerySource = ref<string | null>(null);
const jumpVersion = ref(0);
const filterCount = computed(() => [filterHasImages.value, filterHasCode.value,
  filterHasAttachments.value, filterTagId.value != null].filter(Boolean).length);
function resetFilters() {
  filterHasImages.value = filterHasCode.value = filterHasAttachments.value = false;
  filterTagId.value = null;
}
const visited = reactive({ chats: true, images: false, timeline: false });
const reader = ref<InstanceType<typeof MessageView>>();
const currentQuestion = ref("");
function jumpToMessage(id: string, path?: string) {
  conversationInfoDrawerVisible.value = false;
  reader.value?.jumpTo(id, path);
}
function toggleDetails() {
  if (showRightPanel.value) infoHidden.value = !infoHidden.value;
  else conversationInfoDrawerVisible.value = true;
}
const readingVisible = ref(false);
function onMenuCommand(command: string) {
  if (command === "reading") readingVisible.value = true;
  else handleMoreCommand(command);
}
function onShortcut(event: KeyboardEvent) {
  if (readingVisible.value) return;
  if (event.isComposing || !(event.ctrlKey || event.metaKey) || event.altKey ||
      document.querySelector('.el-overlay:not([style*="display: none"]), .lightbox')) return;
  const key = event.key.toLowerCase();
  if (key === "k") {
    event.preventDefault();
    searchInputRef.value?.focus();
    searchInputRef.value?.select();
  } else if (viewMode.value === "chats" && key === "f" && messages.value.length) {
    event.preventDefault();
    reader.value?.openFind();
  } else if (viewMode.value === "chats" && key === "b") {
    event.preventDefault();
    sidebarHidden.value = !sidebarHidden.value;
  }
}
const conversationInfoDrawerVisible = ref(false);
const insightPanelWidth = LAYOUT_WIDTHS.insight;
const searchInputRef = ref<InputInstance>();

const {
  importing,
  importDialogVisible,
  importWizardVisible,
  importWizardStep,
  importWizardTitle,
  importGuides,
  selectedImportGuide,
  importProgress,
  importPhaseLabel,
  importElapsedMs,
  formatImportElapsed,
  importReportVisible,
  lastImportJob,
  openImportWizard,
  importSupportStatusLabel,
  importSupportStatusType,
  importFromDetectedPath,
  selectImportSource,
  backToImportSources,
  pickImportPath,
} = useImportFlow({
  onImported: async () => {
    clearSearch();
    await refreshStats();
    await refreshTags();
    await loadConversations(true, true);
  },
});

const {
  appearanceMode,
  appearanceOptions,
  languageOptions,
  privacyDialogVisible,
  handleMoreCommand,
} = useAppearanceMenu();

const librarySummaryLine = computed(() => {
  if (!stats.value) return "";
  return t("library.summary", {
    conversations: stats.value.conversation_count.toLocaleString(),
    images: stats.value.image_count.toLocaleString(),
    sources: sourceCount.value,
  });
});

const sourceCount = computed(() => {
  const entries = stats.value?.conversation_counts_by_source ?? [];
  return entries.filter((item) => item.count > 0).length;
});

const navItems = computed(() => [
  {
    id: "chats" as const,
    icon: ChatLineRound,
    label: t("nav.chats"),
    count: stats.value?.conversation_count ?? null,
  },
  {
    id: "timeline" as const,
    icon: Clock,
    label: t("nav.timeline"),
    count: stats.value?.conversation_count ?? null,
  },
  {
    id: "images" as const,
    icon: Picture,
    label: t("nav.images"),
    count: stats.value?.image_count ?? null,
  },
]);

const PAGE_SIZE = 100;
const listOffset = ref(0);
const hasMoreConversations = ref(true);
const loadingMore = ref(false);

const listTotalHint = computed(() => {
  if (
    starredOnly.value ||
    starredMessagesMode.value ||
    filterHasImages.value ||
    filterHasCode.value ||
    filterHasAttachments.value ||
    filterTagId.value ||
    listQuery.value.trim()
  ) {
    return null;
  }
  if (filterSource.value) {
    const entry = stats.value?.conversation_counts_by_source?.find(
      (item) => item.source === filterSource.value,
    );
    return entry?.count ?? null;
  }
  return stats.value?.conversation_count ?? null;
});

const sourceNavItems = computed(() => {
  const counts = new Map(
    (stats.value?.conversation_counts_by_source ?? []).map((item) => [
      item.source,
      item.count,
    ]),
  );
  const items: Array<{ id: string | null; label: string; count: number }> = [
    {
      id: null,
      label: t("filter.allConversations"),
      count: stats.value?.conversation_count ?? 0,
    },
  ];

  const seen = new Set<string>();
  for (const source of KNOWN_DATA_SOURCES) {
    seen.add(source);
    items.push({
      id: source,
      label: sourceLabel(source),
      count: counts.get(source) ?? 0,
    });
  }

  for (const entry of stats.value?.conversation_counts_by_source ?? []) {
    if (seen.has(entry.source)) {
      continue;
    }
    items.push({
      id: entry.source,
      label: sourceLabel(entry.source),
      count: entry.count,
    });
  }

  return items;
});

const visibleSourceNavItems = computed(() =>
  sourceNavItems.value.filter(
    (item) => item.id === null || item.count > 0 || item.id === filterSource.value,
  ),
);

const activeConversation = computed(() =>
  conversations.value.find((item) => item.id === activeId.value) ?? null,
);

const displayConversation = computed(
  () => activeConversation.value ?? fetchedConversation.value,
);

const displayConversationTitle = computed(
  () => displayConversation.value?.title ?? t("conversation.details"),
);

const displayConversationSource = computed(
  () => displayConversation.value?.source ?? "chatgpt",
);

const activeTagIds = computed(() => {
  if (!displayConversation.value) return [];
  return tags.value
    .filter((tag) => displayConversation.value!.tags.includes(tag.name))
    .map((tag) => tag.id);
});

async function refreshStats() {
  stats.value = await getStats();
}

async function refreshTags() {
  tags.value = await listTags();
}

async function loadStarredMessages() {
  const request = ++starredRequest;
  starredMessagesLoading.value = true;
  try {
    const hits = await listStarredMessages({
      source: filterSource.value,
      limit: 500,
    });
    if (request === starredRequest) starredMessageHits.value = hits;
  } catch (error) {
    if (request === starredRequest) ElMessage.error(String(error));
  } finally {
    if (request === starredRequest) starredMessagesLoading.value = false;
  }
}

async function loadConversations(reset = true, selectFirst = false) {
  if (reset) {
    clearTimeout(filterTimer);
    loadingMore.value = false;
    listLoading.value = true;
    listOffset.value = 0;
    hasMoreConversations.value = true;
  } else {
    if (listLoading.value || loadingMore.value || !hasMoreConversations.value) {
      return;
    }
    loadingMore.value = true;
  }

  const request = ++listRequest;
  const selected = activeId.value;
  const resume = !selected && !selectFirst && !conversations.value.length && !listQuery.value && !filterSource.value
    ? localStorage.getItem("chatilus-last-conversation") : null;
  try {
    const batch = await listConversations({
      query: listQuery.value.trim() || undefined,
      starredOnly: starredOnly.value,
      hasImages: filterHasImages.value,
      hasCode: filterHasCode.value,
      hasAttachments: filterHasAttachments.value,
      tagId: filterTagId.value,
      source: filterSource.value,
      limit: PAGE_SIZE,
      offset: listOffset.value,
    });

    if (request !== listRequest) return;
    if (reset) {
      conversations.value = batch;
    } else {
      const existing = new Set(conversations.value.map((item) => item.id));
      conversations.value = [
        ...conversations.value,
        ...batch.filter((item) => !existing.has(item.id)),
      ];
    }

    listOffset.value = conversations.value.length;
    hasMoreConversations.value = batch.length === PAGE_SIZE;

    if (
      reset &&
      viewMode.value === "chats" &&
      !searchMode.value &&
      !starredMessagesMode.value &&
      selected === activeId.value &&
      !activeSearchHitId.value &&
      (selectFirst || !conversations.value.some((item) => item.id === selected))
    ) {
      activeId.value = conversations.value.find(c => c.id === resume)?.id ?? conversations.value[0]?.id ?? null;
    }
  } catch (error) {
    if (request === listRequest) {
      if (reset) conversations.value = [];
      hasMoreConversations.value = false;
      ElMessage.error(String(error));
    }
  } finally {
    if (request === listRequest) {
      listLoading.value = false;
      loadingMore.value = false;
    }
  }
}

async function loadMoreConversations() {
  await loadConversations(false);
}

function handleImportReportOpenTimeline() {
  viewMode.value = "timeline";
}

function handleImportReportStartSearch() {
  viewMode.value = "chats";
  void nextTick(() => {
    searchInputRef.value?.focus();
  });
}


function clearSearch() {
  searchRequest++;
  searchLoading.value = false;
  searchError.value = "";
  searchQuery.value = "";
  searchMode.value = false;
  searchHits.value = [];
  activeSearchHitId.value = null;
  highlightedImage.value = null;
}

function toggleStarredOnlyFilter() {
  const next = !starredOnly.value;
  starredOnly.value = next;
  if (next) {
    starredMessagesMode.value = false;
  }
}

async function toggleStarredMessagesFilter() {
  const next = !starredMessagesMode.value;
  starredMessagesMode.value = next;
  if (next) {
    starredOnly.value = false;
    clearSearch();
    await loadStarredMessages();
  } else {
    await loadConversations();
  }
}

async function handleSearch(event: KeyboardEvent) {
  if (event.isComposing) return;
  const query = searchQuery.value.trim();
  if (!query) {
    clearSearch();
    return;
  }

  sidebarHidden.value = false;
  const request = ++searchRequest;
  viewMode.value = "chats";
  searchMode.value = true;
  starredMessagesMode.value = false;
  searchHits.value = [];
  searchError.value = "";
  searchLoading.value = true;
  activeSearchHitId.value = null;
  highlightedImage.value = null;
  try {
    const hits = await searchMessages(query);
    if (request === searchRequest) searchHits.value = hits;
  } catch (error) {
    if (request === searchRequest) searchError.value = String(error);
  } finally {
    if (request === searchRequest) searchLoading.value = false;
  }
}

function selectConversation(id: string) {
  clearSearch();
  starredMessagesMode.value = false;
  viewMode.value = "chats";
  activeId.value = id;
}

function handleNavClick(id: (typeof navItems.value)[number]["id"]) {
  if (id === "timeline" && !visited.timeline) timelineSource.value = filterSource.value;
  if (id === "images" && !visited.images) gallerySource.value = filterSource.value;
  viewMode.value = id;
}

function clearGalleryScope() {
  galleryMonth.value = null;
  galleryConversationId.value = null;
}

function openConversationFromGallery(conversationId: string, messageId: string, path: string) {
  selectConversation(conversationId);
  jumpVersion.value++;
  activeSearchHitId.value = messageId || null;
  highlightedImage.value = path;
}

function openConversationFromTimeline(conversationId: string, messageId?: string) {
  selectConversation(conversationId);
  jumpVersion.value++;
  activeSearchHitId.value = messageId ?? null;
}

function openGalleryFromTimeline(options: { month?: string; conversationId?: string }) {
  gallerySource.value = timelineSource.value;
  galleryMonth.value = options.month ?? null;
  galleryConversationId.value = options.conversationId ?? null;
  viewMode.value = "images";
}

function openSearchHit(hit: SearchHit) {
  jumpVersion.value++;
  highlightedImage.value = null;
  activeSearchHitId.value = hit.message_id;
  activeId.value = hit.conversation_id;
}

function formatHitTime(timestamp: number | null) {
  if (!timestamp) return "";
  return formatDateTime(timestamp, locale.value as AppLocale, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function searchHitRoleLabel(hit: SearchHit) {
  if (hit.role === "user") return t("common.you");
  if (hit.role === "assistant") return sourceLabel(hit.source ?? "chatgpt");
  if (hit.role === "system") {
    const src = hit.source?.toLowerCase();
    if (src === "cursor" || src === "codex") return sourceLabel(src);
    return t("common.system");
  }
  return hit.role;
}

async function toggleConversationStar() {
  const conversation = displayConversation.value;
  if (!conversation) return;
  const next = !conversation.is_starred;
  await setConversationStarred(conversation.id, next);
  conversation.is_starred = next;
  await refreshStats();
  if (activeId.value === conversation.id && starredOnly.value) await loadConversations();
}

async function toggleConversationStarFromList(id: string, starred: boolean) {
  await setConversationStarred(id, starred);
  const item = conversations.value.find((conv) => conv.id === id);
  if (item) item.is_starred = starred;
  await refreshStats();
}

async function toggleMessageStar(messageId: string, starred: boolean) {
  await setMessageStarred(messageId, starred);
  const item = messages.value.find((message) => message.id === messageId);
  if (item) item.is_starred = starred;
  await refreshStats();
  if (starredMessagesMode.value) {
    await loadStarredMessages();
    if (!starred && activeSearchHitId.value === messageId) {
      activeSearchHitId.value = null;
    }
  }
}

async function handleExportMarkdown() {
  const conversation = displayConversation.value;
  if (!conversation) return;

  const defaultName = `${conversation.title.replace(/[\\/:*?"<>|]/g, "_")}.md`;
  const outputPath = await save({
    defaultPath: defaultName,
    filters: [{ name: "Markdown", extensions: ["md"] }],
    title: t("conversation.exportDialogTitle"),
  });

  if (!outputPath) return;

  exporting.value = true;
  try {
    const result = await exportConversationMarkdown(
      conversation.id,
      outputPath,
    );
    ElMessage.success(t("conversation.exportSuccess", { count: result.message_count }));
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    exporting.value = false;
  }
}

async function handleCreateTag(name: string) {
  try {
    await createTag(name);
    await refreshTags();
    ElMessage.success(t("tags.created", { name }));
  } catch (error) {
    ElMessage.error(String(error));
  }
}

async function handleDeleteTag(tagId: number) {
  try {
    await deleteTag(tagId);
    if (filterTagId.value === tagId) {
      filterTagId.value = null;
    }
    await refreshTags();
    await loadConversations();
    ElMessage.success(t("tags.deleted"));
  } catch (error) {
    ElMessage.error(String(error));
  }
}

async function handleSaveTags(tagIds: number[]) {
  const conversation = displayConversation.value;
  if (!conversation) return;
  try {
    conversation.tags = await setConversationTags(conversation.id, tagIds);
    await refreshTags();
    if (activeId.value === conversation.id && filterTagId.value != null) await loadConversations();
    ElMessage.success(t("tags.updated"));
  } catch (error) {
    ElMessage.error(String(error));
  }
}

watch(activeId, async (id, _previous, onCleanup) => {
  conversationInfoDrawerVisible.value = false;
  currentQuestion.value = "";
  messages.value = [];
  fetchedConversation.value = null;
  messageLoading.value = !!id;
  if (!id) return;

  // 即使连续选择 A → B → A，也只允许最后一次请求更新正文和摘要。
  let current = true;
  onCleanup(() => {
    current = false;
  });
  try {
    const [body, summary] = await Promise.all([
      getMessages(id),
      activeConversation.value ?? getConversation(id),
    ]);
    if (!current) return;
    fetchedConversation.value = summary;
    if (summary) localStorage.setItem("chatilus-last-conversation", id);
    messages.value = body;
  } catch (error) {
    if (current) ElMessage.error(String(error));
  } finally {
    if (current) messageLoading.value = false;
  }
});

watch(showRightPanel, (visible) => {
  if (visible) {
    conversationInfoDrawerVisible.value = false;
  }
});

watch(viewMode, (mode) => {
  visited[mode] = true;
  conversationInfoDrawerVisible.value = false;
});

watch(
  [listQuery, starredOnly, filterHasImages, filterHasCode, filterHasAttachments, filterTagId, filterSource],
  ([query], [previousQuery]) => {
    if (starredMessagesMode.value) {
      void loadStarredMessages();
      return;
    }
    if (viewMode.value === "chats" && !searchMode.value) {
      activeSearchHitId.value = null;
      highlightedImage.value = null;
    }
    if (query !== previousQuery && query.trim()) {
      // 在防抖窗口内就废弃旧列表和分页请求，避免旧结果短暂覆盖新条件。
      listRequest++;
      listLoading.value = true;
      loadingMore.value = false;
      clearTimeout(filterTimer);
      filterTimer = setTimeout(() => void loadConversations(), 200);
    } else {
      void loadConversations();
    }
  },
);

let removeKeyboardShortcuts: (() => void) | undefined;

onUnmounted(() => {
  clearTimeout(filterTimer);
  window.removeEventListener("keydown", onShortcut);
  removeKeyboardShortcuts?.();
});

onMounted(async () => {
  window.addEventListener("keydown", onShortcut);
  removeKeyboardShortcuts = installDesktopBehaviors();
  await refreshStats();
  await refreshTags();
  await loadConversations();
});
</script>

<template>
  <el-config-provider :locale="elementLocale">
  <el-container class="app-shell">
    <nav class="nav-tabs" :aria-label="t('nav.mainViews')">
      <div class="brand-mark" data-tauri-drag-region aria-hidden="true">
        <svg viewBox="0 0 40 40" width="33" height="33" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"><path d="M33 32Q24 31 18 34C8 34 3 26 3 19A16 16 0 1 1 34 25L36 33Z"/><path d="M33 27C27 36 12 32 11 21C10 9 27 8 28 18C29 26 18 27 18 20Q18 17 21 17"/><path stroke-width="1.6" d="M11 21L3 18M14 14L10 6M21 12L23 4M27 16L34 13M28 22L34 24"/></svg>
      </div>
      <button v-for="item in navItems" :key="item.id" class="nav-tab" type="button"
        :class="{ active: viewMode === item.id }" :aria-current="viewMode === item.id ? 'page' : undefined"
        :title="item.label" @click="handleNavClick(item.id)">
        <el-icon :size="21"><component :is="item.icon" /></el-icon>
        <span class="nav-label">{{ item.label }}</span>
      </button>
    </nav>
    <el-header class="topbar titlebar" height="var(--cl-toolbar-height)">
      <div class="titlebar-left">
        <div class="brand" data-tauri-drag-region>
          <strong class="brand-name" data-tauri-drag-region>Chatilus</strong>
        </div>
        <button v-if="viewMode === 'chats'" class="sidebar-toggle" type="button"
          :title="t('reader.sidebar') + ' · Ctrl+B'" :aria-expanded="!sidebarHidden"
          :aria-label="t('reader.sidebar')" @click="sidebarHidden = !sidebarHidden">
          <el-icon :size="17"><Expand v-if="sidebarHidden" /><Fold v-else /></el-icon>
        </button>
      </div>
      <el-input
        ref="searchInputRef"
        v-model="searchQuery"
        clearable
        :placeholder="t('search.placeholder')"
        class="search-input"
        title="Ctrl+K"
        @keyup.enter="handleSearch"
        @keydown.esc="clearSearch"
        @input="(value: string) => { if (!value) clearSearch(); }"
      >
        <template #prefix><el-icon><Search /></el-icon></template>
        <template #suffix><kbd v-if="!searchQuery">Ctrl K</kbd></template>
      </el-input>
      <div class="titlebar-drag" data-tauri-drag-region aria-hidden="true" />
      <div class="titlebar-right">
        <PalettePicker />
        <el-button class="toolbar-btn" :icon="Upload" :loading="importing" @click="openImportWizard">
          {{ t("common.import") }}
        </el-button>
        <el-dropdown trigger="click" @command="onMenuCommand">
          <el-button class="toolbar-btn toolbar-more" :title="t('common.more')">
            <el-icon><More /></el-icon>
          </el-button>
          <template #dropdown>
            <el-dropdown-menu class="more-menu">
              <el-dropdown-item disabled class="menu-stats">
                <span class="menu-stats-label">{{ t("library.overview") }}</span>
                <span class="menu-stats-value">{{ librarySummaryLine }}</span>
              </el-dropdown-item>
              <el-dropdown-item disabled divided class="menu-section">
                {{ t("language.title") }}
              </el-dropdown-item>
              <el-dropdown-item
                v-for="option in languageOptions"
                :key="option.value"
                :command="`lang:${option.value}`"
              >
                <span
                  class="menu-check-item"
                  :class="{ selected: locale === option.value }"
                >
                  {{ option.label }}
                </span>
              </el-dropdown-item>
              <el-dropdown-item disabled divided class="menu-section">
                {{ t("appearance.title") }}
              </el-dropdown-item>
              <el-dropdown-item
                v-for="option in appearanceOptions"
                :key="option.value"
                :command="`appearance:${option.value}`"
              >
                <span
                  class="menu-check-item"
                  :class="{ selected: appearanceMode === option.value }"
                >
                  {{ option.label }}
                </span>
              </el-dropdown-item>
              <el-dropdown-item divided command="reading">{{ t("display.title") }}</el-dropdown-item>
              <el-dropdown-item command="privacy">
                {{ t("privacy.menu") }}
              </el-dropdown-item>
              <el-dropdown-item command="feedback">
                {{ t("feedback.menu") }}
              </el-dropdown-item>
            </el-dropdown-menu>
          </template>
        </el-dropdown>
        <WindowControls />
      </div>
    </el-header>

    <ImportWizardDialog
      v-model:wizard-visible="importWizardVisible"
      v-model:progress-visible="importDialogVisible"
      :wizard-title="importWizardTitle"
      :wizard-step="importWizardStep"
      :import-guides="importGuides"
      :selected-import-guide="selectedImportGuide"
      :phase-label="importPhaseLabel"
      :elapsed-label="formatImportElapsed(importElapsedMs)"
      :progress-percent="importProgress.progress"
      :progress-processed="importProgress.processed"
      :progress-total="importProgress.total"
      :support-status-label="importSupportStatusLabel"
      :support-status-type="importSupportStatusType"
      @select-source="selectImportSource"
      @back="backToImportSources"
      @pick-path="pickImportPath"
      @import-detected="importFromDetectedPath"
    />
    <el-container v-show="viewMode === 'chats'" class="body">
      <el-aside v-show="!sidebarHidden" class="sidebar" :style="{width: sidebarWidth + 'px'}">
        <div v-if="!searchMode" class="sidebar-controls">
          <SourcePicker :items="visibleSourceNavItems" :active-id="filterSource" @select="filterSource = $event" />
          <template v-if="!starredMessagesMode">
            <el-input v-model="listQuery" clearable :placeholder="t('filter.filterTitle')" />
            <div class="filter-row">
              <button type="button" class="filter-chip" :class="{active: starredOnly}"
                :aria-pressed="starredOnly" @click="toggleStarredOnlyFilter">{{ t("filter.starredConversations") }}</button>
              <button type="button" class="filter-chip" @click="toggleStarredMessagesFilter">{{ t("filter.starredMessages") }}</button>
              <el-popover placement="bottom-start" trigger="click" :width="230">
                <template #reference>
                  <button type="button" class="filter-chip" :class="{active: filterCount}">
                    <el-icon><Filter /></el-icon>{{ t("filter.filters") }}{{ filterCount || "" }}
                  </button>
                </template>
                <div class="filter-options">
                  <el-checkbox v-model="filterHasImages">{{ t("filter.hasImages") }}</el-checkbox>
                  <el-checkbox v-model="filterHasCode">{{ t("filter.hasCode") }}</el-checkbox>
                  <el-checkbox v-model="filterHasAttachments">{{ t("filter.hasAttachments") }}</el-checkbox>
                  <el-select v-if="tags.length" v-model="filterTagId" clearable :teleported="false" :placeholder="t('filter.tags')">
                    <el-option v-for="tag in tags" :key="tag.id" :label="tag.name" :value="tag.id" />
                  </el-select>
                  <el-button link :disabled="!filterCount" @click="resetFilters">{{ t("reader.reset") }}</el-button>
                </div>
              </el-popover>
            </div>
          </template>
          <button v-else type="button" class="filter-chip active" @click="toggleStarredMessagesFilter">
            {{ t("filter.clearStarredMessages") }}
          </button>
        </div>

        <div v-if="searchMode" class="search-results">
          <div class="section-title">
            {{ t("search.results") }}
            <span v-if="searchHits.length > 0" class="search-count">
              {{ t("search.hits", { count: searchHits.length }) }}
            </span>
          </div>
          <el-skeleton v-if="searchLoading" animated :rows="6" />
          <el-alert v-else-if="searchError" type="error" :closable="false" :title="searchError" />
          <el-empty v-else-if="searchHits.length === 0" :description="t('search.noHits')" />
          <button
            v-for="hit in searchHits"
            :key="hit.message_id"
            class="search-hit"
            :class="{ 'cl-nav-item-active': hit.message_id === activeSearchHitId }"
            @click="openSearchHit(hit)"
          >
            <div class="hit-header">
              <el-tag
                size="small"
                :type="sourceTagType(hit.source)"
                effect="plain"
              >
                {{ sourceLabel(hit.source) }}
              </el-tag>
              <div class="hit-title">{{ hit.conversation_title }}</div>
            </div>
            <div class="hit-meta">
              <span class="hit-role">{{ searchHitRoleLabel(hit) }}</span>
              <span v-if="hit.create_time" class="hit-time">
                {{ formatHitTime(hit.create_time) }}
              </span>
            </div>
            <div class="hit-snippet" v-html="hit.snippet" />
          </button>
        </div>

        <div v-else-if="starredMessagesMode" class="search-results">
          <div class="section-title">
            {{ t("filter.starredMessages") }}
            <span v-if="starredMessageHits.length > 0" class="search-count">
              {{ t("search.hits", { count: starredMessageHits.length }) }}
            </span>
          </div>
          <el-skeleton v-if="starredMessagesLoading" animated :rows="6" />
          <el-empty
            v-else-if="starredMessageHits.length === 0"
            :description="t('starred.empty')"
          />
          <template v-else>
            <button
              v-for="hit in starredMessageHits"
              :key="hit.message_id"
              class="search-hit"
              :class="{ 'cl-nav-item-active': hit.message_id === activeSearchHitId }"
              @click="openSearchHit(hit)"
            >
              <div class="hit-header">
                <el-tag
                  size="small"
                  :type="sourceTagType(hit.source)"
                  effect="plain"
                >
                  {{ sourceLabel(hit.source) }}
                </el-tag>
                <div class="hit-title">{{ hit.conversation_title }}</div>
              </div>
              <div class="hit-meta">
                <span class="hit-role">{{ searchHitRoleLabel(hit) }}</span>
                <span v-if="hit.create_time" class="hit-time">
                  {{ formatHitTime(hit.create_time) }}
                </span>
              </div>
              <div class="hit-snippet">{{ hit.snippet }}</div>
            </button>
          </template>
        </div>

        <div v-show="!searchMode && !starredMessagesMode" class="sidebar-list-panel">
          <ConversationList
            :conversations="conversations"
            :active-id="activeId"
            :loading="listLoading"
            :loading-more="loadingMore"
            :has-more="hasMoreConversations"
            :loaded-count="conversations.length"
            :total-count="listTotalHint"
            @select="selectConversation"
            @toggle-star="toggleConversationStarFromList"
            @load-more="loadMoreConversations"
          />
        </div>
      </el-aside>
      <div v-show="!sidebarHidden" class="splitter" role="separator" aria-orientation="vertical"
        :aria-label="t('reader.resize')" :title="t('reader.resize')" tabindex="0"
        :aria-valuenow="sidebarWidth" :aria-valuemin="210" :aria-valuemax="maxListWidth"
        @pointerdown="startResize" @pointermove="dragging && resizeSidebar($event.clientX - dragOffset)"
        @lostpointercapture="dragging = false" @dblclick="resizeSidebar(0)"
        @keydown.left.prevent="resizeSidebar(sidebarWidth - 12)" @keydown.right.prevent="resizeSidebar(sidebarWidth + 12)" />

      <el-main class="main">
        <div class="main-layout">
          <MessageView
            ref="reader"
            :key="activeId ?? 'none'"
            :conversation-id="activeId"
            :current-question="currentQuestion"
            :visible="viewMode === 'chats'"
            @question="currentQuestion = $event"
            @manage-tags="tagDialogVisible = true"
            :messages="messages"
            :title="displayConversationTitle"
            :data-source="displayConversationSource"
            :loading="messageLoading || exporting"
            :conversation-starred="displayConversation?.is_starred ?? false"
            :conversation-tags="displayConversation?.tags ?? []"
            :jump-version="jumpVersion"
            :highlight-message-id="activeSearchHitId"
            :highlight-image-path="highlightedImage"
            :show-info-button="!!displayConversation"
            @toggle-conversation-star="toggleConversationStar"
            @export-markdown="handleExportMarkdown"
            @toggle-message-star="toggleMessageStar"
            @open-conversation-info="toggleDetails"
          />
          <ConversationInfo
            v-if="displayConversation && showInspector"
            :current-question="currentQuestion"
            @jump="jumpToMessage"
            @hide="infoHidden = true"
            :conversation="displayConversation"
            :messages="messages"
          />
        </div>
      </el-main>
    </el-container>

    <el-main v-if="visited.timeline" v-show="viewMode === 'timeline'" class="main gallery-main">
      <TimelineView
        :key="`${stats?.conversation_count ?? 0}:${timelineSource ?? 'all'}`"
        v-model:filter-source="timelineSource"
        :total-count="stats?.conversation_count ?? null"
        :conversation-counts-by-source="stats?.conversation_counts_by_source ?? []"
        @open-conversation="openConversationFromTimeline"
        @open-message="openConversationFromTimeline"
        @open-gallery="openGalleryFromTimeline"
      />
    </el-main>

    <el-main v-if="visited.images" v-show="viewMode === 'images'" class="main gallery-main">
      <ImageGallery
        :key="stats?.image_count ?? 0"
        v-model:filter-source="gallerySource"
        @clear-scope="clearGalleryScope"
        :filter-month="galleryMonth"
        :filter-conversation-id="galleryConversationId"
        :total-count="stats?.image_count ?? null"
        :generated-count="stats?.generated_image_count ?? null"
        :upload-count="stats?.upload_image_count ?? null"
        :image-counts-by-source="stats?.image_counts_by_source ?? []"
        @open-conversation="openConversationFromGallery"
      />
    </el-main>

    <el-drawer
      v-if="viewMode === 'chats'"
      v-model="conversationInfoDrawerVisible"
      :title="t('conversation.info')"
      direction="rtl"
      :size="insightPanelWidth"
      append-to-body
    >
      <ConversationInfo
        v-if="displayConversation"
        variant="drawer"
        :current-question="currentQuestion"
        @jump="jumpToMessage"
        :conversation="displayConversation"
        :messages="messages"
      />
    </el-drawer>

    <TagDialog
      v-model:visible="tagDialogVisible"
      :tags="tags"
      :selected-tag-ids="activeTagIds"
      @save="handleSaveTags"
      @create-tag="handleCreateTag"
      @delete-tag="handleDeleteTag"
    />

    <ImportReportDialog
      v-model:visible="importReportVisible"
      :job="lastImportJob"
      @open-timeline="handleImportReportOpenTimeline"
      @start-search="handleImportReportStartSearch"
    />

    <ReadingSettings v-model="readingVisible" />
    <PrivacyDataDialog
      v-model:visible="privacyDialogVisible"
      :db-path="stats?.db_path"
    />
  </el-container>
  </el-config-provider>
</template>

<style scoped>
.app-shell {
  height: 100vh;
  height: 100dvh;
  padding: 0 var(--cl-gap) var(--cl-gap) calc(var(--cl-rail-width) + var(--cl-gap));
  background: var(--cl-canvas);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.topbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0;
  margin-right: calc(-1 * var(--cl-gap));
  flex-shrink: 0;
}

.titlebar-left {
  display: flex;
  align-items: center;
  gap: 12px;
  padding-left: 11px;
  flex: 0 0 var(--cl-sidebar-width);
}

@media (max-width: 1120px) {
  .titlebar-left { flex-basis: 180px; }
}

.titlebar-drag {
  flex: 1;
  min-width: 24px;
  align-self: stretch;
}

.titlebar-right {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
  padding-right: 0;
}

.brand {
  display: flex;
  align-items: center;
  flex-shrink: 0;
}

.brand-name {
  font-size: 21px;
  font-weight: 700;
  color: var(--cl-text);
  letter-spacing: -0.02em;
  flex-shrink: 0;
}

.nav-tabs {
  position: absolute;
  inset: 0 auto 0 0;
  width: var(--cl-rail-width);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  background: linear-gradient(var(--cl-rail), color-mix(in srgb, var(--cl-rail), black 15%));
  color: #e1eaf1;
}
.brand-mark {
  height: var(--cl-toolbar-height);
  color: var(--cl-rail-active);
  display: grid;
  place-items: center;
  margin-bottom: 4px;
}
.brand-mark svg { pointer-events: none; }
.nav-tab {
  border: 0;
  background: transparent;
  cursor: pointer;
  width: 38px;
  height: 38px;
  border-radius: 9px;
  display: grid;
  place-items: center;
  transition: background .15s ease;
}
.nav-tab:hover { background: #ffffff19; }
.nav-tab.active { background: var(--cl-rail-active); color: var(--cl-rail); }
.nav-tab:focus-visible { outline-color: white; outline-offset: 2px; }
.nav-label {
  position: absolute;
  width: 1px;
  height: 1px;
  clip-path: inset(50%);
  overflow: hidden;
}

.sidebar-list-panel {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.search-input {
  width: clamp(190px, 26vw, 420px);
  flex-shrink: 1;
}
.search-input :deep(.el-input__wrapper) {
  min-height: 35px;
  background: var(--cl-inspector);
}
kbd { font: 11px "Segoe UI", sans-serif; color: var(--cl-text-muted); }

.toolbar-btn {
  --el-button-bg-color: transparent;
  --el-button-border-color: transparent;
  --el-button-text-color: var(--cl-text-muted);
  --el-button-hover-bg-color: var(--cl-hover);
  --el-button-hover-border-color: var(--cl-border);
  --el-button-hover-text-color: var(--cl-text);
}

.toolbar-more {
  min-width: 36px;
  padding-inline: 10px;
  font-size: 16px;
  letter-spacing: 0.08em;
}

:deep(.more-menu .menu-stats) {
  display: flex;
  flex-direction: column;
  gap: 2px;
  line-height: 1.35;
  cursor: default;
  opacity: 1;
}

.menu-stats-label {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--cl-text-faint);
}

.menu-stats-value {
  font-size: 12px;
  color: var(--cl-text-muted);
}

:deep(.more-menu .menu-section) {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--cl-text-faint);
  cursor: default;
  opacity: 1;
}

.menu-check-item {
  display: inline-flex;
  align-items: center;
  min-width: 120px;
}

.menu-check-item::before {
  content: "";
  display: inline-block;
  width: 1em;
  margin-right: 6px;
}

.menu-check-item.selected {
  color: var(--cl-text);
  font-weight: 500;
}

.menu-check-item.selected::before {
  content: "✓";
}

.body {
  min-height: 0;
  flex: 1;
}

.sidebar {
  width: var(--cl-sidebar-width);
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  border-radius: var(--cl-radius);
  background: var(--cl-panel);
  min-height: 0;
  overflow: hidden;
}

.sidebar-controls {
  padding: 12px 12px 6px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex-shrink: 0;
}

.sidebar-toggle, .filter-chip {
  display: inline-flex; align-items: center; justify-content: center;
  gap: 4px; cursor: pointer; background: transparent; color: var(--cl-text-muted);
  border: 0; border-radius: 6px; padding: 6px 4px; font-size: 12px;
}
.sidebar-controls :deep(.el-input__wrapper) {
  box-shadow: none;
  background: var(--cl-inspector);
}
.sidebar-controls :deep(.el-input__wrapper.is-focus) {
  box-shadow: inset 0 0 0 1px var(--cl-accent);
}
.sidebar-toggle:hover { background: var(--cl-hover); }
.filter-row { display: flex; flex-wrap: wrap; gap: 4px; }
.filter-chip { flex: 1 auto; white-space: nowrap; }
.filter-options { display: grid; gap: 4px; }
.filter-options .el-button { margin-top: 8px; }
.splitter { width: var(--cl-gap); flex-shrink: 0; border-radius: 6px; z-index: 2; cursor: col-resize; touch-action: none; }
.splitter:hover, .splitter:focus-visible { background: var(--cl-search-spotlight-ring); }
.filter-chip:hover {
  background: var(--cl-hover);
  color: var(--cl-text);
}

.filter-chip.active {
  background: var(--cl-nav-item-active-bg);
  color: var(--cl-search-spotlight-bar);
  font-weight: 650;
}

.tag-filter-inline {
  width: 96px;
  flex-shrink: 0;
}

.sidebar > .conversation-list,
.sidebar > .search-results {
  flex: 1;
  min-height: 0;
}

.search-results {
  overflow: auto;
  flex: 1;
}

.section-title {
  padding: 12px 16px 8px;
  font-size: 12px;
  color: var(--cl-text-muted);
  font-weight: 600;
}

.search-results .section-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.search-count {
  font-weight: 500;
  font-size: 11px;
}

.search-hit {
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 12px 16px;
  cursor: pointer;
  border-bottom: 1px solid var(--cl-border);
}

.search-hit:hover:not(.cl-nav-item-active) {
  background: var(--cl-accent-soft);
}

.hit-header {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.hit-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--cl-text);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hit-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 4px;
  font-size: 11px;
  color: var(--cl-text-muted);
}

.hit-role {
  font-weight: 600;
  color: var(--cl-text);
}

.hit-time {
  font-variant-numeric: tabular-nums;
}

.hit-snippet {
  margin-top: 6px;
  font-size: 12px;
  color: var(--cl-text-muted);
  line-height: 1.5;
}

.main {
  position: relative;
  padding: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.main-layout {
  display: flex;
  gap: var(--cl-gap);
  flex: 1;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.main-layout :deep(.message-view) {
  border-radius: var(--cl-radius);
  overflow: hidden;
  flex: 1;
  min-width: 0;
}

.gallery-main {
  padding: 0;
  overflow: hidden;
  flex: 1;
  min-height: 0;
}

</style>
