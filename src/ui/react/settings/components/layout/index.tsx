import { useLayoutEffect, useRef } from "preact/hooks";
import { Outlet, useLocation } from "react-router";

import { Header, PageTitle } from "../header/index.tsx";
import { Navigation } from "../navigation/index.tsx";
import { PageGuard } from "./PageGuard.tsx";
import cs from "./index.module.css";

/** окно как в Подоконнике 5.x: меню слева, справа — страница; поиск и кнопки окна сверху справа */
export function Layout() {
  const location = useLocation();
  const contentRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    contentRef.current?.scrollTo({ top: 0, left: 0, behavior: "instant" });
  }, [location.pathname, location.search]);

  return (
    <div className={cs.layout}>
      <Navigation />
      <main ref={contentRef} className={cs.main}>
        <Header />
        <div className={cs.page}>
          <PageTitle />
          <PageGuard page={location.pathname}>
            <Outlet />
          </PageGuard>
        </div>
      </main>
    </div>
  );
}
