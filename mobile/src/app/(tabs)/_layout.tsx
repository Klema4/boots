import { Redirect } from 'expo-router';
import { useSession } from '../../lib/session';
import AppTabs from '../../ui/AppTabs';

export default function TabsLayout() {
  const { api } = useSession();
  return api ? <AppTabs /> : <Redirect href="/pair" />;
}
