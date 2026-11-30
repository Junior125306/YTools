<script setup lang="ts">
import { ref, onMounted, onUnmounted, computed } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { enable as enableAutostart, disable as disableAutostart } from '@tauri-apps/plugin-autostart'
import { homeDir } from '@tauri-apps/api/path'
import {
  NForm, NFormItem, NInput,
  NSwitch, NInputNumber, NSelect, NList, NListItem,
  NButton, NSpace, NIcon, NText, NTag, NDivider, useThemeVars, useMessage
} from 'naive-ui'
import { AddOutline, TrashOutline, CloseOutline, SettingsOutline, RefreshOutline } from '@vicons/ionicons5'
import { useTheme } from '../composables/useTheme'
import { ACCENT, tealAlpha, cyanAlpha } from '../constants/theme'
import KeybindingInput from '../components/KeybindingInput.vue'

const themeVars = useThemeVars()
const message = useMessage()

import {
  getConfig,
  setFontSize,
  setFontFamily,
  setLineHeight,
  setAutoStart,
  setSearchDirectories,
  setDefaultNotesLocation,
  setTheme,
  resetConfig,
  setShortcuts,
  setLaunchers,
  DEFAULT_SHORTCUTS,
  MAX_LAUNCHERS,
  LAUNCH_PATH_TOKEN,
  type AppConfig,
  type LauncherConfig,
  type ShortcutsConfig
} from '../utils/configStore'

const currentWindow = getCurrentWindow()
const { changeTheme, themeMode } = useTheme()

// 检查是否是赛博朋克主题
const isCyberpunk = computed(() => themeMode.value === 'cyberpunk')

// ==== 主题颜色变量 ====
// 主色调（根据当前应用的主题）
const primaryColor = computed(() => isCyberpunk.value ? ACCENT.cyan : ACCENT.teal)
const primaryColorLight = computed(() => isCyberpunk.value ? ACCENT.cyanHover : ACCENT.tealSoft)
const primaryColorDark = computed(() => isCyberpunk.value ? ACCENT.cyanPressed : ACCENT.tealHover)

const tealColor = ACCENT.teal
const tealColorAlpha = tealAlpha
const cyanColor = ACCENT.cyan
const cyanColorAlpha = cyanAlpha

// 次要色（黄色 - 仅赛博朋克）
const accentColor = computed(() => '#ffcc66')

// 半透明颜色（根据当前应用的主题）
const primaryColorAlpha = (alpha: number) => {
  if (isCyberpunk.value) {
    return `rgba(92, 207, 230, ${alpha})`
  }
  return tealAlpha(alpha)
}

// 黄色半透明（赛博朋克次要色）
const accentColorAlpha = (alpha: number) => `rgba(255, 204, 102, ${alpha})`

// 背景色
const bgDark = computed(() => '#0f1419')

// 计算刷新按钮的颜色（根据主题）
const resetButtonColor = computed(() => {
  if (themeMode.value === 'cyberpunk') {
    return primaryColor.value
  } else if (themeMode.value === 'dark' || (themeMode.value === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches)) {
    return primaryColor.value
  } else {
    return primaryColorDark.value
  }
})

const localConfig = ref<AppConfig>({
  fontSize: 16,
  fontFamily: "Consolas, 'Courier New', monospace",
  lineHeight: 1.6,
  autoStart: false,
  searchDirectories: [],
  defaultNotesLocation: '',
  notes: [],
  theme: 'system',
  shortcuts: {
    showMainWindow: 'Alt+Space',
    showSearchWindow: 'Ctrl+Space'
  },
  launchers: []
})

// 加载状态
const isLoading = ref(true)
const isAddingLauncher = ref(false)
const isDetectingLaunchers = ref(false)

// 计算显示的路径（实际路径或提示文本）
const displayPath = computed(() => {
  return localConfig.value.defaultNotesLocation || '使用默认位置 (~/.ytools)'
})

// 获取实际要复制的路径
const getActualPath = async () => {
  if (localConfig.value.defaultNotesLocation) {
    return localConfig.value.defaultNotesLocation
  }
  // 如果没有自定义路径，使用默认路径
  const home = await homeDir()
  return `${home}.ytools`
}

// 字体族选项
const fontFamilyOptions = [
  { label: 'Consolas (等宽)', value: "Consolas, 'Courier New', monospace" },
  { label: '微软雅黑', value: "'Microsoft YaHei', sans-serif" },
  { label: '黑体', value: "'SimHei', sans-serif" },
  { label: '楷体', value: "'KaiTi', serif" },
  { label: '系统等宽字体', value: "monospace" }
]

// 行高选项
const lineHeightOptions = [
  { label: '1.4 (紧凑)', value: 1.4 },
  { label: '1.6 (标准)', value: 1.6 },
  { label: '1.8 (舒适)', value: 1.8 },
  { label: '2.0 (宽松)', value: 2.0 }
]

// 加载配置
const loadSettings = async () => {
  try {
    isLoading.value = true
    const config = await getConfig()
    localConfig.value = { 
      ...config,
      searchDirectories: Array.isArray(config.searchDirectories) ? config.searchDirectories : [],
      launchers: Array.isArray(config.launchers) ? config.launchers : []
    }
  } catch {
    message.error('加载设置失败')
  } finally {
    isLoading.value = false
  }
}

// 添加搜索目录
const addDirectory = async () => {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: '选择搜索目录'
    })
    
    if (selected && typeof selected === 'string') {
      if (!Array.isArray(localConfig.value.searchDirectories)) {
        localConfig.value.searchDirectories = []
      }
      if (!localConfig.value.searchDirectories.includes(selected)) {
        localConfig.value.searchDirectories.push(selected)
      }
    }
  } catch {
    message.error('选择目录失败')
  }
}

// 删除搜索目录
const removeDirectory = (index: number) => {
  localConfig.value.searchDirectories.splice(index, 1)
}

const launcherPathKey = (path: string) => path.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase()

const errorText = (err: unknown, fallback: string) => {
  if (typeof err === 'string' && err.trim()) return err
  if (err instanceof Error && err.message.trim()) return err.message
  return fallback
}

// 选择 exe，并读取名称、路径和图标
const addLauncher = async () => {
  if (isAddingLauncher.value || localConfig.value.launchers.length >= MAX_LAUNCHERS) return
  isAddingLauncher.value = true
  try {
    const selected = await open({
      directory: false,
      multiple: false,
      title: '选择启动程序',
      filters: [{ name: '应用程序', extensions: ['exe'] }]
    })
    if (!selected || typeof selected !== 'string') return
    const exists = localConfig.value.launchers.some(
      (item) => launcherPathKey(item.exePath) === launcherPathKey(selected)
    )
    if (exists) {
      message.warning('该程序已添加')
      return
    }
    const info = await invoke<LauncherConfig>('inspect_launcher', { path: selected })
    localConfig.value.launchers.push({
      name: info.name,
      exePath: info.exePath,
      icon: info.icon || '',
      args: info.args?.length ? info.args : [LAUNCH_PATH_TOKEN]
    })
    if (!info.icon) {
      message.warning('已添加，但没有读取到图标')
    }
  } catch (err) {
    message.error(errorText(err, '读取程序信息失败'))
  } finally {
    isAddingLauncher.value = false
  }
}

const moveLauncher = (index: number, delta: number) => {
  const list = localConfig.value.launchers
  const target = index + delta
  if (target < 0 || target >= list.length) return
  const current = list[index]
  list[index] = list[target]
  list[target] = current
}

const removeLauncher = (index: number) => {
  localConfig.value.launchers.splice(index, 1)
}

const detectLaunchers = async () => {
  if (isDetectingLaunchers.value) return
  isDetectingLaunchers.value = true
  try {
    const found = await invoke<LauncherConfig[]>('detect_shell_launchers')
    if (!found.length) {
      message.warning('没有在文件夹右键菜单里找到 Cursor、IDEA、WebStorm 或 VS Code')
      return
    }
    let added = 0
    let duplicated = 0
    let overflow = 0
    for (const item of found) {
      if (!item.exePath) continue
      const exists = localConfig.value.launchers.some(
        (launcher) => launcherPathKey(launcher.exePath) === launcherPathKey(item.exePath)
      )
      if (exists) {
        duplicated += 1
        continue
      }
      if (localConfig.value.launchers.length >= MAX_LAUNCHERS) {
        overflow += 1
        continue
      }
      localConfig.value.launchers.push({
        name: item.name,
        exePath: item.exePath,
        icon: item.icon || '',
        args: item.args?.length ? item.args : [LAUNCH_PATH_TOKEN]
      })
      added += 1
    }
    if (added > 0 && overflow > 0) {
      message.success(`已添加 ${added} 个编辑器，另有 ${overflow} 个因超过 ${MAX_LAUNCHERS} 个上限未添加。请保存后生效`)
    } else if (added > 0) {
      message.success(`已添加 ${added} 个编辑器，请保存后生效`)
    } else if (duplicated > 0) {
      message.info('这些编辑器已在列表中')
    } else {
      message.warning('没有可添加的编辑器')
    }
  } catch (err) {
    message.error(errorText(err, '识别编辑器失败'))
  } finally {
    isDetectingLaunchers.value = false
  }
}

// 选择笔记位置
const selectNotesLocation = async () => {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: '选择默认笔记位置'
    })
    
    if (selected && typeof selected === 'string') {
      localConfig.value.defaultNotesLocation = selected
    }
  } catch {
    message.error('选择目录失败')
  }
}

// 打开路径所在目录
const handleOpenPath = async () => {
  try {
    const path = await getActualPath()
    // 调用 Rust 命令打开文件夹
    await invoke('open_directory', { path })
  } catch {
    message.error('打开目录失败')
  }
}

// 保存设置
const handleSave = async () => {
  try {
    await setFontSize(localConfig.value.fontSize)
    await setFontFamily(localConfig.value.fontFamily)
    await setLineHeight(localConfig.value.lineHeight)
    await setAutoStart(localConfig.value.autoStart)
    await setSearchDirectories(localConfig.value.searchDirectories)
    localConfig.value.launchers = localConfig.value.launchers.map((item) => {
      const trimmed = item.name.trim()
      if (trimmed) return { ...item, name: trimmed }
      const file = item.exePath.split(/[/\\]/).pop() || item.exePath
      return { ...item, name: file.replace(/\.exe$/i, '') || file }
    })
    await setLaunchers(localConfig.value.launchers)
    await setDefaultNotesLocation(localConfig.value.defaultNotesLocation)
    await setTheme(localConfig.value.theme)

    // 保存快捷键配置
    await setShortcuts(localConfig.value.shortcuts)

    // 应用快捷键更新到全局快捷键
    try {
      await invoke('update_global_shortcuts', {
        showMain: localConfig.value.shortcuts.showMainWindow,
        showSearch: localConfig.value.shortcuts.showSearchWindow
      })
    } catch {
      message.warning('快捷键更新失败，请重启应用')
    }

    // 应用主题切换
    changeTheme(localConfig.value.theme as 'light' | 'dark' | 'cyberpunk' | 'system')

    // 应用开机启动设置
    try {
      if (localConfig.value.autoStart) {
        await enableAutostart()
      } else {
        await disableAutostart()
      }
    } catch {
      // 开机启动设置失败时不影响其他配置
    }

    // 通知主窗口重新加载配置
    try {
      const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow')
      const mainWindow = await WebviewWindow.getByLabel('main')
      if (mainWindow) {
        await mainWindow.emit('settings-saved', {})
      }
    } catch {
      // 主窗口通知失败不影响保存
    }

    // 显示成功提示（不关闭窗口）
    message.success('设置已保存', { duration: 2000 })
  } catch {
    message.error('保存设置失败')
  }
}

// 重置为默认值
const handleReset = async () => {
  try {
    await resetConfig()
    await loadSettings()
    message.success('已重置为默认设置', { duration: 2000 })
  } catch {
    message.error('重置设置失败')
  }
}

// 获取所有快捷键（用于冲突检测）
const getAllShortcuts = () => {
  return [
    localConfig.value.shortcuts.showMainWindow,
    localConfig.value.shortcuts.showSearchWindow
  ]
}

// 恢复单个快捷键为默认值（仅更新本地状态）
const resetShortcut = (key: keyof ShortcutsConfig) => {
  const defaultValue = DEFAULT_SHORTCUTS[key]
  localConfig.value.shortcuts[key] = defaultValue
}

// 关闭窗口
let unlistenFocus: (() => void) | null = null
let unlistenBlur: (() => void) | null = null
let reloadOnNextFocus = false
let focusEpoch = 0

const closeWindow = async () => {
  reloadOnNextFocus = true
  await currentWindow.hide()
}

// 处理键盘事件
const handleKeydown = (e: KeyboardEvent) => {
  if (e.key === 'Escape') {
    closeWindow()
  }
}

// 初始化
onMounted(async () => {
  await loadSettings()
  document.addEventListener('keydown', handleKeydown)

  // 文件对话框和切换窗口只会失焦，窗口仍然可见，不能把未保存的修改冲掉。
  // 只有关闭（隐藏）后再打开，才重新加载已保存的配置。
  unlistenBlur = await currentWindow.listen('tauri://blur', async () => {
    const epoch = focusEpoch
    const visible = await currentWindow.isVisible()
    if (epoch !== focusEpoch) return
    if (!visible) {
      reloadOnNextFocus = true
    }
  })

  unlistenFocus = await currentWindow.listen('tauri://focus', async () => {
    focusEpoch += 1
    if (!reloadOnNextFocus) return
    reloadOnNextFocus = false
    await loadSettings()
  })
})

onUnmounted(() => {
  document.removeEventListener('keydown', handleKeydown)
  unlistenFocus?.()
  unlistenBlur?.()
  unlistenFocus = null
  unlistenBlur = null
})
</script>

<template>
  <div class="settings-window" :class="{ 'cyberpunk-mode': isCyberpunk }">
    <!-- 固定头部 -->
    <div class="settings-header">
      <h2 class="settings-title" :class="{ 'cyberpunk-title': isCyberpunk }">设置</h2>
      <NButton text circle @click="closeWindow" title="关闭 (ESC)" class="close-button">
        <template #icon>
          <NIcon size="20"><CloseOutline /></NIcon>
        </template>
      </NButton>
    </div>

    <!-- 可滚动内容区域 -->
    <div class="settings-content">
      <!-- 加载状态 -->
      <div v-if="isLoading" class="loading-container">
        <NSpace vertical align="center" :size="16">
          <NIcon size="40" :component="SettingsOutline" />
          <NText depth="3">加载设置中...</NText>
        </NSpace>
      </div>

      <NForm v-else label-placement="left" label-width="100">
        <!-- 主题设置 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">主题设置</NDivider>
        
        <!-- 四宫格主题选择器 -->
        <div class="theme-selector">
          <!-- 第一行 -->
          <div class="theme-row">
            <!-- 亮色主题 -->
            <div 
              class="theme-card light-card" 
              :class="{ active: localConfig.theme === 'light' }"
              @click="localConfig.theme = 'light'"
            >
              <div class="theme-preview light-preview">
                <div class="preview-gradient"></div>
                <div class="preview-accent"></div>
              </div>
              <div class="theme-info">
                <span class="theme-icon">☀️</span>
                <span class="theme-name">亮色</span>
              </div>
              <div v-if="localConfig.theme === 'light'" class="check-mark">✓</div>
            </div>
            
            <!-- 暗色主题 -->
            <div 
              class="theme-card dark-card" 
              :class="{ active: localConfig.theme === 'dark' }"
              @click="localConfig.theme = 'dark'"
            >
              <div class="theme-preview dark-preview">
                <div class="preview-gradient"></div>
                <div class="preview-accent"></div>
              </div>
              <div class="theme-info">
                <span class="theme-icon">🌙</span>
                <span class="theme-name">暗色</span>
              </div>
              <div v-if="localConfig.theme === 'dark'" class="check-mark">✓</div>
            </div>
          </div>
          
          <!-- 第二行 -->
          <div class="theme-row">
            <!-- 赛博朋克主题 -->
            <div 
              class="theme-card cyberpunk-card" 
              :class="{ active: localConfig.theme === 'cyberpunk' }"
              @click="localConfig.theme = 'cyberpunk'"
            >
              <div class="theme-preview cyberpunk-preview">
                <div class="preview-gradient"></div>
                <div class="neon-line cyan"></div>
                <div class="neon-line yellow"></div>
              </div>
              <div class="theme-info">
                <span class="theme-icon">⚡</span>
                <span class="theme-name">cyberpunk</span>
              </div>
              <div v-if="localConfig.theme === 'cyberpunk'" class="check-mark">✓</div>
            </div>
            
            <!-- 跟随系统主题 -->
            <div 
              class="theme-card system-card" 
              :class="{ active: localConfig.theme === 'system' }"
              @click="localConfig.theme = 'system'"
            >
              <div class="theme-preview system-preview">
                <div class="half-light"></div>
                <div class="system-divider"></div>
                <div class="half-dark"></div>
              </div>
              <div class="theme-info">
                <span class="theme-icon">🔄</span>
                <span class="theme-name">跟随系统</span>
              </div>
              <div v-if="localConfig.theme === 'system'" class="check-mark">✓</div>
            </div>
          </div>
        </div>

        <!-- 通用设置 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">通用设置</NDivider>
        <NFormItem label="开机启动">
          <NSwitch v-model:value="localConfig.autoStart" />
        </NFormItem>

        <!-- 快捷键设置 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">快捷键</NDivider>
        
        <NFormItem label="主窗口">
          <div style="display: flex; align-items: center; gap: 8px;">
            <KeybindingInput 
              v-model="localConfig.shortcuts.showMainWindow"
              :existing-shortcuts="getAllShortcuts()"
            />
            <NButton 
              text
              circle
              size="small"
              @click="resetShortcut('showMainWindow')"
              :disabled="localConfig.shortcuts.showMainWindow === DEFAULT_SHORTCUTS.showMainWindow"
              title="重置为默认"
              :style="{ 
                flexShrink: 0,
                color: localConfig.shortcuts.showMainWindow !== DEFAULT_SHORTCUTS.showMainWindow ? resetButtonColor : undefined
              }"
              :class="{ 'cyberpunk-reset-btn': isCyberpunk && localConfig.shortcuts.showMainWindow !== DEFAULT_SHORTCUTS.showMainWindow }"
            >
              <template #icon>
                <NIcon :size="18">
                  <RefreshOutline />
                </NIcon>
              </template>
            </NButton>
          </div>
        </NFormItem>

        <NFormItem label="搜索窗口">
          <div style="display: flex; align-items: center; gap: 8px;">
            <KeybindingInput 
              v-model="localConfig.shortcuts.showSearchWindow"
              :existing-shortcuts="getAllShortcuts()"
            />
            <NButton 
              text
              circle
              size="small"
              @click="resetShortcut('showSearchWindow')"
              :disabled="localConfig.shortcuts.showSearchWindow === DEFAULT_SHORTCUTS.showSearchWindow"
              title="重置为默认"
              :style="{ 
                flexShrink: 0,
                color: localConfig.shortcuts.showSearchWindow !== DEFAULT_SHORTCUTS.showSearchWindow ? resetButtonColor : undefined
              }"
              :class="{ 'cyberpunk-reset-btn': isCyberpunk && localConfig.shortcuts.showSearchWindow !== DEFAULT_SHORTCUTS.showSearchWindow }"
            >
              <template #icon>
                <NIcon :size="18">
                  <RefreshOutline />
                </NIcon>
              </template>
            </NButton>
          </div>
        </NFormItem>

        <!-- 编辑器设置 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">编辑器设置</NDivider>
        
        <NFormItem label="字体大小">
          <NInputNumber 
            v-model:value="localConfig.fontSize" 
            :min="12" 
            :max="32"
            :step="2"
            style="width: 150px"
          >
            <template #suffix>px</template>
          </NInputNumber>
        </NFormItem>

        <NFormItem label="字体族">
          <NSelect 
            v-model:value="localConfig.fontFamily" 
            :options="fontFamilyOptions"
            style="width: 100%"
          />
        </NFormItem>

        <NFormItem label="行高">
          <NSelect 
            v-model:value="localConfig.lineHeight" 
            :options="lineHeightOptions"
            style="width: 150px"
          />
        </NFormItem>

        <!-- 搜索设置 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">搜索设置</NDivider>
        <NFormItem label="搜索目录">
          <NSpace vertical style="width: 100%">
            <NList v-if="localConfig.searchDirectories.length > 0" bordered style="max-height: 200px; overflow-y: auto">
              <NListItem v-for="(dir, index) in localConfig.searchDirectories" :key="index">
                <template #suffix>
                  <NButton text @click="removeDirectory(index)" type="error">
                    <template #icon>
                      <NIcon><TrashOutline /></NIcon>
                    </template>
                  </NButton>
                </template>
                <NText>{{ dir }}</NText>
              </NListItem>
            </NList>
            <NText v-else depth="3" style="padding: 16px; text-align: center">
              暂无搜索目录
            </NText>
            <NButton @click="addDirectory" dashed block>
              <template #icon>
                <NIcon><AddOutline /></NIcon>
              </template>
              添加目录
            </NButton>
          </NSpace>
        </NFormItem>

        <!-- 启动项 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">启动项</NDivider>
        <div class="launcher-section">
          <NText depth="3" class="launcher-help">
            最多 {{ MAX_LAUNCHERS }} 个。搜索窗口选中文件夹后，按 Alt+1 到 Alt+{{ MAX_LAUNCHERS }} 用对应程序打开。可从文件夹右键菜单识别 Cursor、IDEA、WebStorm 和 VS Code。
          </NText>
          <div
            v-for="(launcher, index) in localConfig.launchers"
            :key="launcher.exePath"
            class="launcher-card"
          >
            <div class="launcher-card-top">
              <img v-if="launcher.icon" :src="launcher.icon" alt="" class="launcher-icon" />
              <span v-else class="launcher-icon launcher-icon-empty" />
              <NInput
                v-model:value="launcher.name"
                size="small"
                placeholder="显示名称"
                class="launcher-name-input"
              />
              <NTag size="small" :bordered="false">Alt+{{ index + 1 }}</NTag>
            </div>
            <NText depth="3" class="launcher-path" :title="launcher.exePath">{{ launcher.exePath }}</NText>
            <div class="launcher-actions">
              <NButton
                text
                size="small"
                :disabled="index === 0"
                @click="moveLauncher(index, -1)"
              >
                上移
              </NButton>
              <NButton
                text
                size="small"
                :disabled="index === localConfig.launchers.length - 1"
                @click="moveLauncher(index, 1)"
              >
                下移
              </NButton>
              <NButton text size="small" type="error" @click="removeLauncher(index)">
                删除
              </NButton>
            </div>
          </div>
          <NText v-if="localConfig.launchers.length === 0" depth="3" class="launcher-empty">
            尚未添加启动项
          </NText>
          <NButton
            block
            secondary
            :loading="isDetectingLaunchers"
            @click="detectLaunchers"
          >
            识别本机编辑器
          </NButton>
          <NButton
            dashed
            block
            :disabled="localConfig.launchers.length >= MAX_LAUNCHERS"
            :loading="isAddingLauncher"
            @click="addLauncher"
          >
            <template #icon>
              <NIcon><AddOutline /></NIcon>
            </template>
            添加程序
          </NButton>
        </div>

        <!-- 笔记设置 -->
        <NDivider title-placement="left" :class="{ 'cyberpunk-divider': isCyberpunk }">笔记设置</NDivider>
        <NFormItem label="默认笔记位置">
          <div class="notes-location-container">
            <NText 
              class="notes-location-path"
              :title="displayPath"
              @click="handleOpenPath"
            >
              {{ displayPath }}
            </NText>
            <NButton @click="selectNotesLocation" size="small">修改</NButton>
          </div>
        </NFormItem>
      </NForm>
    </div>

    <!-- 固定底部 -->
    <div class="settings-footer">
      <NButton 
        @click="handleReset" 
        type="error" 
        secondary 
        size="small"
        :class="{ 'cyberpunk-button-error': isCyberpunk }"
      >
        重置设置
      </NButton>
      <NSpace :size="8">
        <NButton 
          @click="closeWindow" 
          size="small"
          :class="{ 'cyberpunk-button-secondary': isCyberpunk }"
        >
          取消
        </NButton>
        <NButton 
          @click="handleSave" 
          type="primary" 
          size="small"
          :class="{ 'cyberpunk-button-primary': isCyberpunk }"
        >
          保存
        </NButton>
      </NSpace>
    </div>
  </div>
</template>

<style scoped>
.settings-window {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background-color: v-bind('themeVars.bodyColor');
  overflow: hidden;
}

/* 固定头部 */
.settings-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  border-bottom: 1px solid v-bind('themeVars.dividerColor');
  background-color: v-bind('themeVars.cardColor');
  flex-shrink: 0;
  -webkit-app-region: drag;
}

.settings-title {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  color: v-bind('themeVars.textColor1');
}

.close-button {
  -webkit-app-region: no-drag;
}

/* 可滚动内容区域 */
.settings-content {
  flex: 1;
  overflow-y: auto;
  padding: 16px 16px;
}

/* 自定义细滚动条 */
.settings-content::-webkit-scrollbar {
  width: 6px;
}

.settings-content::-webkit-scrollbar-track {
  background: transparent;
}

.settings-content::-webkit-scrollbar-thumb {
  background: v-bind('themeVars.scrollbarColor');
  border-radius: 3px;
}

.settings-content::-webkit-scrollbar-thumb:hover {
  background: v-bind('themeVars.scrollbarColorHover');
}

/* 固定底部 */
.settings-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 20px;
  border-top: 1px solid v-bind('themeVars.dividerColor');
  background-color: v-bind('themeVars.cardColor');
  flex-shrink: 0;
}

.loading-container {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 400px;
  padding: 60px 20px;
}

/* 默认笔记位置样式 */
.notes-location-container {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
}

.notes-location-path {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
  padding: 4px 8px;
  border-radius: 4px;
  transition: background-color 0.2s ease;
  font-size: 13px;
}

.notes-location-path:hover {
  background-color: v-bind('themeVars.hoverColor');
  color: v-bind('themeVars.primaryColor');
}

.launcher-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 8px;
}

.launcher-help,
.launcher-empty {
  font-size: 12px;
  line-height: 1.5;
}

.launcher-card {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 8px;
  border: 1px solid v-bind('themeVars.dividerColor');
  border-radius: 8px;
}

.launcher-card-top {
  display: flex;
  align-items: center;
  gap: 6px;
}

.launcher-icon {
  width: 20px;
  height: 20px;
  object-fit: contain;
  flex-shrink: 0;
}

.launcher-icon-empty {
  display: inline-block;
  border-radius: 4px;
  background: v-bind('themeVars.dividerColor');
}

.launcher-name-input {
  flex: 1;
  min-width: 0;
}

.launcher-path {
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.launcher-actions {
  display: flex;
  justify-content: flex-end;
  gap: 4px;
}

/* 全局 message 样式调整 - 调整到垂直中间 */
:deep(.n-message-container) {
  top: 50% !important;
  transform: translateY(-50%) !important;
}

/* ==================== 四宫格主题选择器样式 ==================== */

.theme-selector {
  width: 100%;
  padding: 8px 0;
  margin-bottom: 8px;
}

.theme-row {
  display: flex;
  justify-content: center;
  gap: 16px;
  margin-bottom: 12px;
}

.theme-row:last-child {
  margin-bottom: 0;
}

.theme-card {
  flex: 1;
  max-width: 160px;
  position: relative;
  border-radius: 10px;
  overflow: hidden;
  cursor: pointer;
  transition: all 0.3s cubic-bezier(0.4, 0, 0.2, 1);
  border: 2px solid rgba(156, 163, 175, 0.2);
  background: v-bind('themeVars.cardColor');
}

.theme-card:hover {
  transform: translateY(-2px);
}

/* 亮色主题卡片 - 更浅的紫色 */
.theme-card.light-card {
  border-color: v-bind('tealColorAlpha(0.15)');
}

.theme-card.light-card:hover,
.theme-card.light-card.active {
  border-color: v-bind('tealColorAlpha(0.5)');
  box-shadow: 0 4px 16px v-bind('tealColorAlpha(0.2)');
}

/* 暗色主题卡片 - 深紫色 */
.theme-card.dark-card {
  border-color: rgba(13, 148, 136, 0.2);
}

.theme-card.dark-card:hover,
.theme-card.dark-card.active {
  border-color: rgba(13, 148, 136, 0.5);
  box-shadow: 0 4px 16px rgba(13, 148, 136, 0.2);
}

/* 赛博朋克主题卡片 - 青色霓虹 */
.theme-card.cyberpunk-card {
  border-color: v-bind('cyanColorAlpha(0.2)');
}

.theme-card.cyberpunk-card:hover,
.theme-card.cyberpunk-card.active {
  border-color: v-bind('cyanColorAlpha(0.5)');
  box-shadow: 0 4px 16px v-bind('cyanColorAlpha(0.2)');
}

/* 跟随系统主题卡片 - 浅紫色边框 + 内部滚动渐变线 */
.theme-card.system-card {
  border-color: v-bind('tealColorAlpha(0.15)');
}

.theme-card.system-card:hover,
.theme-card.system-card.active {
  border-color: v-bind('tealColorAlpha(0.5)');
  box-shadow: 0 4px 16px v-bind('tealColorAlpha(0.2)');
}

/* 主题预览区域 */
.theme-preview {
  height: 70px;
  position: relative;
  overflow: hidden;
}

/* 勾选标记 */
.check-mark {
  position: absolute;
  top: 6px;
  right: 6px;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: v-bind('primaryColor');
  color: v-bind('bgDark');
  display: flex;
  align-items: center;
  justify-content: center;
  font-weight: bold;
  font-size: 12px;
  z-index: 10;
  box-shadow: 0 2px 8px v-bind('primaryColorAlpha(0.4)');
}

/* 主题信息区域 */
.theme-info {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 8px 6px;
  background: v-bind('themeVars.cardColor');
}

.theme-icon {
  font-size: 15px;
  line-height: 1;
}

.theme-name {
  font-size: 12px;
  font-weight: 500;
  color: v-bind('themeVars.textColor1');
}

/* ==================== 亮色主题预览 ==================== */

.light-preview .preview-gradient {
  width: 100%;
  height: 100%;
  background: linear-gradient(135deg, 
    #fafaf9 0%,
    #f5f5f4 50%,
    #e7e5e4 100%
  );
}

.light-preview .preview-accent {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  height: 8px;
  background: linear-gradient(90deg, 
    v-bind('primaryColor') 0%,
    v-bind('primaryColorLight') 100%
  );
}

/* ==================== 暗色主题预览 ==================== */

.dark-preview .preview-gradient {
  width: 100%;
  height: 100%;
  background: linear-gradient(135deg,
    #18181c 0%,
    #101014 100%
  );
}

.dark-preview .preview-accent {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  height: 8px;
  background: linear-gradient(90deg,
    v-bind('primaryColorDark') 0%,
    v-bind('primaryColor') 100%
  );
  box-shadow: 0 0 8px v-bind('primaryColorAlpha(0.5)');
}

/* ==================== 赛博朋克主题预览 ==================== */

.cyberpunk-preview .preview-gradient {
  width: 100%;
  height: 100%;
  background: v-bind('bgDark');
}

.cyberpunk-preview .neon-line {
  position: absolute;
  left: 16px;
  right: 16px;
  height: 3px;
  border-radius: 2px;
}

.cyberpunk-preview .neon-line.cyan {
  top: 23px;
  background: v-bind('primaryColor');
  box-shadow: 
    0 0 8px v-bind('primaryColor'),
    0 0 16px v-bind('primaryColor'),
    0 0 24px v-bind('primaryColorAlpha(0.5)');
}

.cyberpunk-preview .neon-line.yellow {
  top: 40px;
  background: v-bind('accentColor');
  box-shadow: 
    0 0 8px v-bind('accentColor'),
    0 0 16px v-bind('accentColor'),
    0 0 24px v-bind('accentColorAlpha(0.5)');
}

/* ==================== 跟随系统主题预览 ==================== */

.system-preview {
  display: flex;
  position: relative;
}

.system-preview .half-light {
  flex: 1;
  background: linear-gradient(to right,
    #f5f5f4 0%,
    #e7e5e4 100%
  );
}

.system-preview .half-dark {
  flex: 1;
  background: linear-gradient(to left,
    #101014 0%,
    #18181c 100%
  );
}

.system-preview .system-divider {
  position: absolute;
  left: 50%;
  top: 0;
  bottom: 0;
  width: 4px;
  transform: translateX(-50%);
}

/* ==================== 响应式调整 ==================== */

@media (max-width: 500px) {
  .theme-row {
    gap: 12px;
  }
  
  .theme-card {
    max-width: 145px;
  }
  
  .theme-preview {
    height: 60px;
  }
  
  .theme-name {
    font-size: 11px;
  }
  
  .theme-icon {
    font-size: 14px;
  }
}

/* ==================== 赛博朋克霓虹效果 ==================== */

/* 窗口标题霓虹效果 */
.cyberpunk-title {
  color: v-bind('primaryColor') !important;
  text-shadow: 
    0 0 6px v-bind('primaryColorAlpha(0.6)'),
    0 0 12px v-bind('primaryColorAlpha(0.3)');
  animation: title-glow 3s ease-in-out infinite;
}

@keyframes title-glow {
  0%, 100% {
    text-shadow: 
      0 0 6px v-bind('primaryColorAlpha(0.6)'),
      0 0 12px v-bind('primaryColorAlpha(0.3)');
  }
  50% {
    text-shadow: 
      0 0 8px v-bind('primaryColorAlpha(0.8)'),
      0 0 16px v-bind('primaryColorAlpha(0.5)');
  }
}

/* 分隔线霓虹效果 */
/* 系统卡片的滚动渐变线动画 - 保持原彩色渐变并流转 */
.system-preview .system-divider {
  background: linear-gradient(to bottom,
    v-bind('tealColor') 0%,
    v-bind('cyanColor') 33.33%,
    v-bind('accentColor') 66.66%,
    v-bind('tealColor') 100%
  );
  background-size: 100% 300%;
  animation: gradient-scroll 2s linear infinite;
}

@keyframes gradient-scroll {
  0% {
    background-position: 0% 0%;
  }
  100% {
    background-position: 0% 100%;
  }
}

:deep(.cyberpunk-divider) {
  .n-divider__line {
    background: linear-gradient(90deg,
      v-bind('primaryColor') 0%,
      v-bind('accentColor') 50%,
      v-bind('primaryColor') 100%
    );
    height: 2px !important;
    box-shadow: 
      0 0 6px v-bind('primaryColorAlpha(0.6)'),
      0 0 12px v-bind('primaryColorAlpha(0.4)'),
      0 0 18px v-bind('accentColorAlpha(0.3)');
    animation: neon-pulse 2s ease-in-out infinite;
  }
  
  .n-divider__title {
    color: v-bind('primaryColor');
    text-shadow: 
      0 0 4px v-bind('primaryColorAlpha(0.4)'),
      0 0 8px v-bind('primaryColorAlpha(0.25)');
    font-weight: 600;
  }
}

/* 主按钮霓虹效果（保存） */
:deep(.cyberpunk-button-primary) {
  background: v-bind('primaryColor') !important;
  border-color: v-bind('primaryColor') !important;
  box-shadow: 
    0 0 12px v-bind('primaryColorAlpha(0.6)'),
    0 0 24px v-bind('primaryColorAlpha(0.4)'),
    0 4px 8px rgba(0, 0, 0, 0.3) !important;
  transition: all 0.3s ease;
}

:deep(.cyberpunk-button-primary:hover) {
  box-shadow: 
    0 0 16px v-bind('primaryColorAlpha(0.8)'),
    0 0 32px v-bind('primaryColorAlpha(0.6)'),
    0 0 48px v-bind('primaryColorAlpha(0.4)'),
    0 4px 12px rgba(0, 0, 0, 0.4) !important;
  transform: translateY(-1px);
}

:deep(.cyberpunk-button-primary:active) {
  box-shadow: 
    0 0 8px v-bind('primaryColorAlpha(0.6)'),
    0 0 16px v-bind('primaryColorAlpha(0.4)'),
    0 2px 4px rgba(0, 0, 0, 0.3) !important;
  transform: translateY(0);
}

/* 次要按钮霓虹效果（取消） */
:deep(.cyberpunk-button-secondary) {
  border-color: v-bind('primaryColorAlpha(0.5)') !important;
  box-shadow: 
    0 0 8px v-bind('primaryColorAlpha(0.3)'),
    0 2px 6px rgba(0, 0, 0, 0.2) !important;
}

:deep(.cyberpunk-button-secondary:hover) {
  border-color: v-bind('primaryColorAlpha(0.8)') !important;
  box-shadow: 
    0 0 12px v-bind('primaryColorAlpha(0.5)'),
    0 0 24px v-bind('primaryColorAlpha(0.3)'),
    0 4px 8px rgba(0, 0, 0, 0.3) !important;
}

/* 错误按钮霓虹效果（重置） */
:deep(.cyberpunk-button-error) {
  border: 1px solid #ff6b73 !important;
  color: #ff6b73 !important;
  box-shadow: 
    0 0 6px rgba(255, 107, 115, 0.4),
    0 0 12px rgba(255, 107, 115, 0.2),
    0 2px 4px rgba(0, 0, 0, 0.2) !important;
}

:deep(.cyberpunk-button-error:hover) {
  border: 1px solid #ff6b73 !important;
  background: rgba(255, 107, 115, 0.08) !important;
  box-shadow: 
    0 0 8px rgba(255, 107, 115, 0.5),
    0 0 16px rgba(255, 107, 115, 0.3),
    0 0 24px rgba(255, 107, 115, 0.2),
    0 4px 8px rgba(0, 0, 0, 0.3) !important;
  transform: translateY(-1px);
}

/* 滚动条霓虹效果 */
.settings-window.cyberpunk-mode .settings-content::-webkit-scrollbar-thumb {
  background: linear-gradient(180deg, 
    v-bind('primaryColor') 0%, 
    v-bind('primaryColorDark') 50%, 
    v-bind('primaryColor') 100%
  );
  border-radius: 3px;
  box-shadow: 
    0 0 8px v-bind('primaryColorAlpha(0.8)'),
    0 0 16px v-bind('primaryColorAlpha(0.5)');
  animation: scrollbar-pulse 2s ease-in-out infinite;
}

.settings-window.cyberpunk-mode .settings-content::-webkit-scrollbar-thumb:hover {
  background: linear-gradient(180deg, 
    v-bind('primaryColorLight') 0%, 
    v-bind('primaryColor') 50%, 
    v-bind('primaryColorLight') 100%
  );
  box-shadow: 
    0 0 12px v-bind('primaryColorAlpha(1)'),
    0 0 24px v-bind('primaryColorAlpha(0.8)'),
    0 0 36px v-bind('primaryColorAlpha(0.5)');
  animation: scrollbar-pulse-hover 2s ease-in-out infinite;
}

.settings-window.cyberpunk-mode .settings-content::-webkit-scrollbar-track {
  background: v-bind('primaryColorAlpha(0.05)');
  box-shadow: inset 0 0 6px v-bind('primaryColorAlpha(0.2)');
}

/* 赛博朋克主题的刷新按钮霓虹效果 */
.cyberpunk-reset-btn {
  filter: drop-shadow(0 0 4px v-bind('primaryColorAlpha(0.6)'))
          drop-shadow(0 0 8px v-bind('primaryColorAlpha(0.4)'));
  transition: all 0.3s ease;
}

.cyberpunk-reset-btn:hover {
  filter: drop-shadow(0 0 6px v-bind('primaryColorAlpha(0.8)'))
          drop-shadow(0 0 12px v-bind('primaryColorAlpha(0.6)'))
          drop-shadow(0 0 16px v-bind('primaryColorAlpha(0.4)'));
}

/* 霓虹脉冲动画 */
@keyframes neon-pulse {
  0%, 100% {
    opacity: 1;
    box-shadow: 
      0 0 6px v-bind('primaryColorAlpha(0.6)'),
      0 0 12px v-bind('primaryColorAlpha(0.4)'),
      0 0 18px v-bind('accentColorAlpha(0.3)');
  }
  50% {
    opacity: 1;
    box-shadow: 
      0 0 8px v-bind('primaryColorAlpha(0.8)'),
      0 0 16px v-bind('primaryColorAlpha(0.6)'),
      0 0 24px v-bind('accentColorAlpha(0.5)');
  }
}

/* 滚动条呼吸动画 */
@keyframes scrollbar-pulse {
  0%, 100% {
    box-shadow: 
      0 0 8px v-bind('primaryColorAlpha(0.8)'),
      0 0 16px v-bind('primaryColorAlpha(0.6)');
  }
  50% {
    box-shadow: 
      0 0 12px v-bind('primaryColorAlpha(1)'),
      0 0 24px v-bind('primaryColorAlpha(0.8)');
  }
}

@keyframes scrollbar-pulse-hover {
  0%, 100% {
    box-shadow: 
      0 0 12px v-bind('primaryColorAlpha(1)'),
      0 0 24px v-bind('primaryColorAlpha(0.8)'),
      0 0 36px v-bind('primaryColorAlpha(0.5)');
  }
  50% {
    box-shadow: 
      0 0 16px v-bind('primaryColorAlpha(1)'),
      0 0 32px v-bind('primaryColorAlpha(1)'),
      0 0 48px v-bind('primaryColorAlpha(0.6)');
  }
}
</style>
