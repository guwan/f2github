import { Activity, CircleHelp, ScrollText, SlidersHorizontal } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';

export type TabId = 'status' | 'settings' | 'log' | 'about';

export interface RouteDef {
  id: TabId;
  label: string;
  icon: LucideIcon;
}

export const routes: RouteDef[] = [
  { id: 'status', label: '状态', icon: Activity },
  { id: 'settings', label: '设置', icon: SlidersHorizontal },
  { id: 'log', label: '日志', icon: ScrollText },
  { id: 'about', label: '关于', icon: CircleHelp },
];
