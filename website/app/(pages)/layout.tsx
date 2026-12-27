import { Header } from "../../components/Header";
import "./pages.css";

export default function PagesLayout({children}: {children: React.ReactNode}) {
  return (
    <div id="top" className="subpage">
      <Header />
      <main>{children}</main>
    </div>
  );
}
