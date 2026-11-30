// Central palette. Components read `isDark` through @StorageLink('isDark').

export interface AppColors {
  bg: string;
  surface: string;
  card: string;
  text: string;
  subText: string;
  accent: string;
  onAccent: string;
  divider: string;
  placeholder: string;
  danger: string;
  chip: string;
}

export function appColors(dark: boolean): AppColors {
  if (dark) {
    return {
      bg: '#FF121417',
      surface: '#FF1C2026',
      card: '#FF232830',
      text: '#FFE9EDF2',
      subText: '#FF9AA4B0',
      accent: '#FF6C9EFF',
      onAccent: '#FF10141A',
      divider: '#FF333A44',
      placeholder: '#FF2A3038',
      danger: '#FFFF8A80',
      chip: '#FF2B313A'
    };
  }
  return {
    bg: '#FFF5F6F8',
    surface: '#FFFFFFFF',
    card: '#FFFFFFFF',
    text: '#FF1B1F24',
    subText: '#FF6B7280',
    accent: '#FF2F6BED',
    onAccent: '#FFFFFFFF',
    divider: '#FFE7EAEE',
    placeholder: '#FFE9ECF1',
    danger: '#FFD93025',
    chip: '#FFEDF0F5'
  };
}

export const TOOLBAR_HEIGHT: number = 52;
export const CARD_RADIUS: number = 14;
