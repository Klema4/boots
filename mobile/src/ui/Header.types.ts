import type { ReactNode } from 'react';

export type HeaderProps = {
  title: string;
  subtitle?: string;
  left?: ReactNode;
  right?: ReactNode;
  back?: boolean;
};
