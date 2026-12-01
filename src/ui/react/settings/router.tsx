import { Route, Routes } from "react-router";

import { AppsConfiguration } from "./modules/appsConfigurations/infra/infra.tsx";
import { SettingsByMonitor } from "./modules/ByMonitor/infra/index.tsx";
import { DeveloperTools } from "./modules/developer/infra.tsx";
import { Information } from "./modules/extras/infrastructure.tsx";
import { General } from "./modules/general/infra/index.tsx";
import { PodokonnikEffects } from "./modules/podokonnik/infra.tsx";
import { LookView } from "./modules/look/infra.tsx";
import { WallpapersPage } from "./modules/wallpapers/infra.tsx";
import { CursorsPage } from "./modules/cursors/infra.tsx";
import { MusicPage } from "./modules/music/infra.tsx";
import { PetPage } from "./modules/pet/infra.tsx";
import { StudioPage } from "./modules/studio/infra.tsx";
import { VpnPage } from "./modules/vpn/infra.tsx";
import { WindowsFxPage } from "./modules/windowsfx/infra.tsx";
import { IconsPage } from "./modules/icons/infra.tsx";
import { MoreSettings, PodokonnikAppSettings } from "./modules/settingsmore/infra.tsx";
import { ResourcesView } from "./modules/resources/infra.tsx";
import { Security } from "./modules/security/infra.tsx";
import { Shortcuts } from "./modules/shortcuts/infrastructure.tsx";

import { Layout } from "./components/layout/index.tsx";
import { RoutePath } from "./components/navigation/routes.tsx";
import { Home } from "./modules/Home/index.tsx";
import { BannersPage } from "./modules/banners/index.tsx";
import { ThemeView } from "./modules/resources/Theme/View.tsx";
import { SingleWallpaperView } from "./modules/resources/Wallpapers/View.tsx";
import { WidgetView } from "./modules/resources/Widget/View.tsx";

function GeneralWithMore() {
  return (
    <>
      <General />
      <PodokonnikAppSettings />
      <MoreSettings />
    </>
  );
}

export function Routing() {
  return (
    <Routes>
      <Route Component={Layout}>
        <Route index Component={BannersPage} />
        <Route path="overview" Component={Home} />
        <Route path={RoutePath.General} Component={GeneralWithMore} />
        <Route path="look" Component={LookView} />
        <Route path="wallpapers" Component={WallpapersPage} />
        <Route path="cursors" Component={CursorsPage} />
        <Route path="music" Component={MusicPage} />
        <Route path="pet" Component={PetPage} />
        <Route path="studio" Component={StudioPage} />
        <Route path="vpn" Component={VpnPage} />
        <Route path="windows" Component={WindowsFxPage} />
        <Route path="icons" Component={IconsPage} />
        <Route path={RoutePath.Effects} Component={PodokonnikEffects} />
        <Route path={RoutePath.Security} Component={Security} />
        <Route path={RoutePath.Resource + "/*"} Component={ResourcesView} />
        <Route path={RoutePath.SettingsByMonitor} Component={SettingsByMonitor} />
        <Route path={RoutePath.Shortcuts} Component={Shortcuts} />
        <Route path={RoutePath.SettingsByApplication} Component={AppsConfiguration} />
        <Route path={RoutePath.Extras} Component={Information} />
        <Route path={RoutePath.DevTools} Component={DeveloperTools} />
        <Route path="widget" Component={WidgetView} />
        <Route path="theme" Component={ThemeView} />
        <Route path="wallpaper" Component={SingleWallpaperView} />
      </Route>
    </Routes>
  );
}
