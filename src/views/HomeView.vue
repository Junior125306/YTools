<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { NTabs, NTabPane, NButton, NIcon, NSpace, NText, useThemeVars } from 'naive-ui';
import { AddOutline, FolderOpenOutline, SettingsOutline } from '@vicons/ionicons5';
import TextEditor from '../components/TextEditor.vue';
import InputDialog from '../components/InputDialog.vue';
import { initConfig, getFontSize, setFontSize, getFontFamily, getLineHeight, getNotes, setNotes, addNote, removeNote, getDefaultNotesLocation } from '../utils/configStore';
import { showError, showInfo, showWarning, showConfirm } from '../utils/dialogHelper';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { useTheme } from '../composables/useTheme';
import { ACCENT } from '../constants/theme';

const themeVars = useThemeVars();
// 初始化主题并监听主题变更
const { themeMode } = useTheme();

// 检查是否是赛博朋克主题
const isCyberpunk = computed(() => themeMode.value === 'cyberpunk');

// ==== 主题颜色变量 ====
// 主色调（青色 - 赛博朋克固定使用青色）
const primaryColor = computed(() => ACCENT.cyan)
const primaryColorLight = computed(() => ACCENT.cyanHover)

// 次要色（黄色 - 赛博朋克专用）
const accentColor = computed(() => '#ffcc66')

// 半透明颜色函数
const primaryColorAlpha = (alpha: number) => `rgba(92, 207, 230, ${alpha})`
const accentColorAlpha = (alpha: number) => `rgba(255, 204, 102, ${alpha})`

// 笔记列表和当前选中的笔记（完整路径）
const notes = ref<string[]>([]);
const activeNote = ref<string>(''); // 当前激活笔记的完整路径
const content = ref<string>('');
const isSaving = ref(false);
const saveStatus = ref<string>('');
// 已移除 Markdown 模式，使用纯文本编辑
let autoSaveTimer: number | null = null;
let isInitialLoad = true; // 标记是否是初始加载
const editorRef = ref<InstanceType<typeof TextEditor> | null>(null);
const showCreateDialog = ref(false);
const draggingNote = ref('');
const fontSize = ref<number>(16); // 字体大小，默认 16px
const fontFamily = ref<string>("Consolas, 'Courier New', monospace"); // 字体族
const lineHeight = ref<number>(1.6); // 行高

// 辅助函数：从路径提取文件名显示
function getFileName(path: string): string {
  if (!path) return '';
  return path.split(/[/\\]/).pop()?.replace(/\.(md|txt)$/, '') || path;
}

// 从本地存储获取最后编辑的笔记（完整路径）
const getLastActiveNote = () => {
  const lastNote = localStorage.getItem('ytools-last-note');
  return lastNote || '';
};

// 保存当前编辑的笔记到本地存储（完整路径）
const saveLastActiveNote = (path: string) => {
  localStorage.setItem('ytools-last-note', path);
};

// 加载配置
async function loadConfig() {
  try {
    await initConfig(); // 初始化并迁移旧配置
    fontSize.value = await getFontSize();
    fontFamily.value = await getFontFamily();
    lineHeight.value = await getLineHeight();
  } catch {
    fontSize.value = 16;
    fontFamily.value = "Consolas, 'Courier New', monospace";
    lineHeight.value = 1.6;
    await showError('加载配置失败，已使用默认值');
  }
}

// 处理字体大小变化
async function handleFontSizeChange(newSize: number) {
  fontSize.value = newSize;
  try {
    await setFontSize(newSize);
  } catch {
    // 字体大小写入失败时界面仍使用当前值
  }
}

// 加载所有笔记
async function loadNotes() {
  try {
    const noteList = await getNotes();
    notes.value = noteList;
    
    // 获取最后编辑的笔记
    const lastNote = getLastActiveNote();
    // 如果最后编辑的笔记在列表中，选中它；否则选中第一个（如果有）
    if (lastNote && notes.value.includes(lastNote)) {
      activeNote.value = lastNote;
    } else if (notes.value.length > 0) {
      activeNote.value = notes.value[0];
      saveLastActiveNote(activeNote.value);
    } else {
      activeNote.value = '';
    }
  } catch {
    notes.value = [];
    activeNote.value = '';
    await showError('加载笔记列表失败');
  }
}

// 加载笔记内容
async function loadNote(notePath: string) {
  if (!notePath) {
    content.value = '';
    return;
  }
  
  try {
    isInitialLoad = true; // 标记为加载状态
    const noteContent = await invoke<string>('read_note', { filename: notePath });
    content.value = noteContent;
    saveStatus.value = '';
    // 延迟解除初始加载状态，避免 watch 触发
    setTimeout(() => {
      isInitialLoad = false;
    }, 100);
  } catch {
    content.value = '';
    isInitialLoad = false;
  }
}

// 保存笔记
async function saveNote() {
  if (isSaving.value) return;
  
  isSaving.value = true;
  saveStatus.value = 'saving';
  
  try {
    await invoke('save_note', {
      filename: activeNote.value,
      content: content.value,
    });
    saveStatus.value = 'saved';
  } catch {
    saveStatus.value = 'failed';
    await showError('保存笔记失败，请检查文件权限或磁盘空间');
  } finally {
    isSaving.value = false;
  }
}

// 切换笔记
function switchNote(notePath: string) {
  if (activeNote.value !== notePath) {
    activeNote.value = notePath;
    saveLastActiveNote(notePath); // 保存当前选择的笔记
    loadNote(notePath);
  }
}

// 处理内容变化
function handleContentChange() {
  // 不再显示"未保存"状态，只在保存时显示图标
}

// 新建笔记
function createNote() {
  showCreateDialog.value = true;
}

// 处理创建笔记确认
async function handleCreateConfirm(noteName: string) {
  showCreateDialog.value = false;
  
  try {
    const defaultLocation = await getDefaultNotesLocation();
    const fullName = noteName.endsWith('.md') ? noteName : `${noteName}.md`;
    
    // 调用后端创建文件
    const newPath = await invoke<string>('create_note', {
      name: fullName,
      baseDir: defaultLocation
    });
    
    // 检查是否已存在
    const existing = await getNotes();
    if (existing.includes(newPath)) {
      await showWarning(`笔记 "${noteName}" 已存在！`);
      switchNote(newPath);
      return;
    }
    
    // 添加到配置
    await addNote(newPath);
    await loadNotes();
    switchNote(newPath);
    
    await showInfo(`笔记 "${noteName}" 创建成功！`);
  } catch {
    await showError('创建笔记失败');
  }
}

// 处理创建笔记取消
function handleCreateCancel() {
  showCreateDialog.value = false;
}

// 导入笔记，可一次选择多个 md / txt
async function importNote() {
  try {
    const filePaths = await invoke<string[]>('import_note');
    if (!filePaths || filePaths.length === 0) return;

    const existing = await getNotes();
    const seen = new Set(existing);
    const added: string[] = [];
    let skipped = 0;
    for (const filePath of filePaths) {
      if (seen.has(filePath)) {
        skipped += 1;
        continue;
      }
      seen.add(filePath);
      added.push(filePath);
    }

    if (added.length === 0) {
      await showWarning('所选文件已在笔记列表中');
      switchNote(filePaths[0]);
      return;
    }

    await setNotes([...existing, ...added]);
    notes.value = [...existing, ...added];
    switchNote(added[0]);

    if (skipped > 0) {
      await showInfo(`已添加 ${added.length} 个笔记，跳过 ${skipped} 个已存在的`);
    } else if (added.length === 1) {
      await showInfo('笔记已导入');
    } else {
      await showInfo(`已添加 ${added.length} 个笔记`);
    }
  } catch {
    await showError('导入笔记失败');
  }
}

function onNoteDragStart(path: string, event: DragEvent) {
  draggingNote.value = path;
  event.dataTransfer?.setData('text/plain', path);
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move';
  }
}

function onNoteDragOver(event: DragEvent) {
  event.preventDefault();
  if (event.dataTransfer) {
    event.dataTransfer.dropEffect = 'move';
  }
}

async function onNoteDrop(targetPath: string, event: DragEvent) {
  event.preventDefault();
  const source = draggingNote.value || event.dataTransfer?.getData('text/plain') || '';
  draggingNote.value = '';
  if (!source || source === targetPath) return;

  const list = notes.value.slice();
  const from = list.indexOf(source);
  const to = list.indexOf(targetPath);
  if (from < 0 || to < 0) return;

  const moved = list.splice(from, 1)[0];
  if (!moved) return;
  list.splice(to, 0, moved);
  const previous = notes.value;
  notes.value = list;
  try {
    await setNotes(list);
  } catch {
    notes.value = previous;
    await showError('保存笔记顺序失败');
  }
}

// 从列表移除笔记（不删除磁盘文件）
async function deleteNote(notePath: string) {
  const fileName = getFileName(notePath);

  const confirmed = await showConfirm(
    `将「${fileName}」从列表中移除？磁盘上的文件不会被删除。`,
    '移除笔记'
  );

  if (!confirmed) {
    return;
  }

  await removeNote(notePath);
  await loadNotes();

  if (activeNote.value === notePath) {
    if (notes.value.length > 0) {
      switchNote(notes.value[0]);
    } else {
      activeNote.value = '';
      content.value = '';
    }
  }
}

// 自动保存（输入停止 0.8 秒后）
watch(content, () => {
  // 跳过初始加载时的触发
  if (isInitialLoad) {
    return;
  }
  
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
  }
  
  autoSaveTimer = setTimeout(() => {
    saveNote();
  }, 800) as unknown as number;
});

// 监听笔记切换
watch(activeNote, (newNote) => {
  // 切换前清除自动保存定时器
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  loadNote(newNote);
});

// 快捷键处理
function handleKeydown(e: KeyboardEvent) {
  // 如果对话框打开，不处理 ESC 键（让对话框自己处理）
  if (showCreateDialog.value) {
    return;
  }
  
  // ESC：查找面板打开时只关面板；否则隐藏窗口
  if (e.key === 'Escape') {
    if (editorRef.value?.isSearchOpen?.()) {
      editorRef.value.closeSearch?.();
      e.preventDefault();
      e.stopImmediatePropagation();
      return;
    }
    e.preventDefault();
    hideWindow();
    return;
  }
  
  // Ctrl+S 保存
  if ((e.ctrlKey || e.metaKey) && e.key === 's') {
    e.preventDefault();
    saveNote();
  }
}

// 隐藏窗口
async function hideWindow() {
  try {
    const appWindow = getCurrentWindow();
    await appWindow.hide();
  } catch {
    // 隐藏失败时忽略
  }
}

// 打开设置窗口
async function openSettings() {
  try {
    // 检查窗口是否已存在
    const existingWindows = await WebviewWindow.getAll();
    const existingSettings = existingWindows.find(w => w.label === 'settings');
    
    if (existingSettings) {
      // 如果窗口已存在，直接显示和聚焦
      await existingSettings.show();
      await existingSettings.setFocus();
      return;
    }
    
    // 如果窗口不存在，创建新窗口
    const newWindow = new WebviewWindow('settings', {
      url: '/#/settings',
      title: '设置',
      width: 410,
      height: 650,
      minWidth: 380,
      minHeight: 600,
      resizable: true,
      center: true,
      skipTaskbar: true,
      alwaysOnTop: false,
      decorations: false,
      transparent: false,
      visible: true
    });

    // 监听窗口关闭事件，重新加载配置
    newWindow.once('tauri://destroyed', async () => {
      await loadConfig();
    });

    // 监听错误
    newWindow.once('tauri://error', () => {
      showError('打开设置窗口失败');
    });
  } catch (error) {
    await showError('打开设置窗口失败: ' + error);
  }
}

// 存储取消监听器的函数
let unlistenSettings: (() => void) | null = null;
let unlistenSettingsSaved: (() => void) | null = null;

// 初始化
onMounted(async () => {
  await loadConfig(); // 先加载配置
  await loadNotes();
  
  // 加载当前激活的笔记
  if (activeNote.value) {
    await loadNote(activeNote.value);
  }
  
  window.addEventListener('keydown', handleKeydown, true);
  
  // 监听来自托盘菜单的设置事件
  const appWindow = getCurrentWindow();
  unlistenSettings = await appWindow.listen('open-settings', () => {
    openSettings();
  });
  
  // 监听设置保存事件，重新加载配置
  unlistenSettingsSaved = await appWindow.listen('settings-saved', async () => {
    await loadConfig();
  });
  
  // HomeView 初始化完成
});

// 清理事件监听
onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown, true);
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
  }
  // 取消托盘菜单的设置监听
  if (unlistenSettings) {
    unlistenSettings();
  }
  // 取消设置保存事件监听
  if (unlistenSettingsSaved) {
    unlistenSettingsSaved();
  }
});

</script>

<template>
  <div class="app-container" :class="{ 'cyberpunk-mode': isCyberpunk }">
    <template v-if="notes.length > 0">
    <NTabs
      v-model:value="activeNote"
      type="card"
      addable
      closable
      @close="deleteNote"
      @add="createNote"
      @update:value="switchNote"
      class="note-tabs"
      :class="{ 'cyberpunk-tabs': isCyberpunk }"
    >
      <NTabPane
        v-for="notePath in notes"
        :key="notePath"
        :name="notePath"
      >
        <template #tab>
          <span
            class="note-tab-label"
            draggable="true"
            title="拖拽调整顺序"
            @dragstart="onNoteDragStart(notePath, $event)"
            @dragover="onNoteDragOver"
            @drop="onNoteDrop(notePath, $event)"
            @dragend="draggingNote = ''"
          >{{ getFileName(notePath) }}</span>
        </template>
      </NTabPane>

      <!-- Tab 尾部插槽：其他操作按钮 -->
      <template #suffix>
        <NButton 
          quaternary 
          size="small" 
          @click="importNote" 
          style="margin-left: 16px"
          :class="{ 'cyberpunk-import-btn': isCyberpunk }"
        >
          <template #icon>
            <NIcon><FolderOpenOutline /></NIcon>
          </template>
          导入
        </NButton>
        <NButton 
          text 
          size="small" 
          @click="openSettings" 
          style="margin-right: 4px; margin-left: 8px"
          :class="{ 'cyberpunk-settings-btn': isCyberpunk }"
        >
          <template #icon>
            <NIcon size="18"><SettingsOutline /></NIcon>
          </template>
        </NButton>
      </template>
    </NTabs>
    <div class="editor-wrapper">
      <TextEditor
        ref="editorRef"
        v-model="content"
        :height="'100%'"
        :font-size="fontSize"
        :font-family="fontFamily"
        :line-height="lineHeight"
        :save-status="saveStatus"
        @change="handleContentChange"
        @update:fontSize="handleFontSizeChange"
      />
    </div>
    </template>

    <!-- 无笔记状态 -->
    <div v-else class="empty-container">
      <!-- 顶部工具栏 -->
      <div class="empty-toolbar">
        <NSpace align="center">
          <NButton 
            text 
            size="small" 
            @click="openSettings" 
            title="设置"
            :class="{ 'cyberpunk-settings-btn': isCyberpunk }"
          >
            <template #icon>
              <NIcon size="18"><SettingsOutline /></NIcon>
            </template>
          </NButton>
        </NSpace>
      </div>
      <!-- 中间提示区 -->
      <div class="empty-state">
        <NSpace vertical align="center">
          <NText depth="3">暂无笔记</NText>
          <NSpace>
            <NButton 
              @click="createNote"
              :class="{ 'cyberpunk-create-btn': isCyberpunk }"
            >
              <template #icon>
                <NIcon><AddOutline /></NIcon>
              </template>
              新建笔记
            </NButton>
            <NButton 
              @click="importNote"
              :class="{ 'cyberpunk-import-btn': isCyberpunk }"
            >
              <template #icon>
                <NIcon><FolderOpenOutline /></NIcon>
              </template>
              导入笔记
            </NButton>
          </NSpace>
        </NSpace>
      </div>
    </div>

    <!-- 新建笔记对话框 -->
    <InputDialog
      v-model="showCreateDialog"
      title="新建笔记"
      placeholder="请输入笔记名称"
      @confirm="handleCreateConfirm"
      @cancel="handleCreateCancel"
    />
  </div>
</template>

<style scoped>
.app-container {
  display: flex;
  flex-direction: column;
  height: 100vh;
  overflow: hidden;
  background-color: v-bind('themeVars.bodyColor');
}

.note-tabs {
  flex: 0 0 auto;
}

.note-tabs :deep(.n-tabs-pane-wrapper) {
  display: none;
}

.note-tabs :deep(.n-tabs-nav) {
  -webkit-app-region: drag;
  padding: 8px 16px;
  background-color: v-bind('themeVars.cardColor');
  /* 亮色模式下增强底部边框 */
  border-bottom: 1px solid rgba(13, 148, 136, 0.25);
}

.note-tabs :deep(.n-tabs-tab) {
  -webkit-app-region: no-drag;
}

.note-tab-label {
  -webkit-app-region: no-drag;
  cursor: grab;
  user-select: none;
}

.note-tab-label:active {
  cursor: grabbing;
}

/* 新增按钮可点击并加宽 */
.note-tabs :deep(.n-tabs-tab__add) {
  -webkit-app-region: no-drag;
  padding-left: 20px !important;
  padding-right: 20px !important;
}

/* Tab 尾部按钮和文本可点击/不可拖动 */
.note-tabs :deep(.n-tabs-nav__suffix) {
  -webkit-app-region: no-drag;
  margin-right: -4px;
}

.editor-wrapper {
  flex: 1;
  display: flex;
  flex-direction: column;
  padding: 8px 14px 14px 14px;
  min-height: 0;
  overflow: hidden;
}

.empty-container {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.empty-toolbar {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  padding: 8px 16px;
  border-bottom: 1px solid v-bind('themeVars.dividerColor');
  background-color: v-bind('themeVars.cardColor');
  -webkit-app-region: drag;
}

.empty-toolbar :deep(.n-button) {
  -webkit-app-region: no-drag;
}

.empty-state {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
}

/* ==================== 赛博朋克霓虹效果 ==================== */

/* Tab 标签霓虹效果 */
:deep(.cyberpunk-tabs) {
  /* 激活的 Tab */
  .n-tabs-tab.n-tabs-tab--active {
    border-color: v-bind('primaryColor') !important;
    box-shadow: 
      0 0 8px v-bind('primaryColorAlpha(0.5)'),
      0 0 16px v-bind('primaryColorAlpha(0.3)'),
      0 2px 8px rgba(0, 0, 0, 0.3);
  }
  
  .n-tabs-tab.n-tabs-tab--active .n-tabs-tab__label {
    color: v-bind('primaryColor');
    text-shadow: 0 0 8px v-bind('primaryColorAlpha(0.6)');
  }
  
  /* 悬停的 Tab */
  .n-tabs-tab:hover {
    border-color: v-bind('primaryColorAlpha(0.5)') !important;
    box-shadow: 
      0 0 6px v-bind('primaryColorAlpha(0.3)'),
      0 2px 6px rgba(0, 0, 0, 0.2);
  }
  
  /* Tab 边框整体发光 */
  .n-tabs-nav {
    border-bottom: 2px solid v-bind('primaryColorAlpha(0.3)');
    box-shadow: 0 2px 12px v-bind('primaryColorAlpha(0.15)');
  }
  
  /* 新增按钮霓虹效果 */
  .n-tabs-tab--addable {
    border-color: v-bind('primaryColorAlpha(0.4)') !important;
  }
  
  .n-tabs-tab--addable:hover {
    border-color: v-bind('primaryColorAlpha(0.7)') !important;
    box-shadow: 
      0 0 8px v-bind('primaryColorAlpha(0.4)'),
      0 2px 6px rgba(0, 0, 0, 0.2);
  }
  
  .n-tabs-tab--addable .n-icon {
    color: v-bind('primaryColor');
  }
}

/* 设置按钮霓虹效果 - 仅图标变色，背景不变 */
:deep(.cyberpunk-settings-btn) .n-icon {
  color: v-bind('primaryColor');
  filter: drop-shadow(0 0 4px v-bind('primaryColorAlpha(0.6)'));
  transition: all 0.3s ease;
}

:deep(.cyberpunk-settings-btn:hover) .n-icon {
  color: v-bind('primaryColorLight');
  filter: drop-shadow(0 0 8px v-bind('primaryColorAlpha(0.8)'))
          drop-shadow(0 0 12px v-bind('primaryColorAlpha(0.5)'));
}

/* 导入按钮霓虹效果（黄色 - 契合Windows文件夹） */
:deep(.cyberpunk-import-btn) {
  color: v-bind('accentColor') !important;
  transition: all 0.3s ease;
}

:deep(.cyberpunk-import-btn:hover) {
  background: v-bind('accentColorAlpha(0.1)') !important;
  box-shadow: 
    0 0 8px v-bind('accentColorAlpha(0.4)'),
    0 0 16px v-bind('accentColorAlpha(0.2)');
}

:deep(.cyberpunk-import-btn) .n-icon {
  color: v-bind('accentColor');
  filter: drop-shadow(0 0 3px v-bind('accentColorAlpha(0.5)'));
}

:deep(.cyberpunk-import-btn:hover) .n-icon {
  filter: drop-shadow(0 0 6px v-bind('accentColorAlpha(0.7)'));
}

/* 新建笔记按钮霓虹效果（青色 - 赛博朋克主题色） */
:deep(.cyberpunk-create-btn) {
  color: v-bind('primaryColor') !important;
  transition: all 0.3s ease;
}

:deep(.cyberpunk-create-btn:hover) {
  background: v-bind('primaryColorAlpha(0.1)') !important;
  box-shadow: 
    0 0 8px v-bind('primaryColorAlpha(0.4)'),
    0 0 16px v-bind('primaryColorAlpha(0.2)');
}

:deep(.cyberpunk-create-btn) .n-icon {
  color: v-bind('primaryColor');
  filter: drop-shadow(0 0 3px v-bind('primaryColorAlpha(0.5)'));
}

:deep(.cyberpunk-create-btn:hover) .n-icon {
  filter: drop-shadow(0 0 6px v-bind('primaryColorAlpha(0.7)'));
}

:deep(.cyberpunk-create-btn) .n-button__content {
  color: v-bind('primaryColor');
  text-shadow: 0 0 4px v-bind('primaryColorAlpha(0.5)');
}

:deep(.cyberpunk-create-btn:hover) .n-button__content {
  text-shadow: 0 0 6px v-bind('primaryColorAlpha(0.7)');
}
</style>

