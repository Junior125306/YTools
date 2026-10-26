/** 搜索结果类型：目录、普通文件、Windows 快捷方式 */
export type WorkspaceKind = 'dir' | 'file' | 'shortcut'

/** 工作区搜索命中项 */
export interface WorkspaceHit {
  name: string
  path: string
  kind: WorkspaceKind
}
