import { Component, type ComponentChildren } from "preact";
import { Button, Result } from "antd";
import i18n from "i18next";

interface Props {
  /** другая страница — пробуем показать заново */
  page: string;
  children: ComponentChildren;
}

/**
 * Подоконник 6.1.4: ошибка на одной странице настроек стирала всё окно вместе с меню — оставался пустой экран до
 * перезапуска. Теперь ломается только сама страница, с остальными можно работать.
 */
export class PageGuard extends Component<Props, { failed: string | null }> {
  override state = { failed: null };

  static override getDerivedStateFromError(error: unknown) {
    return { failed: String(error) };
  }

  override componentDidCatch(error: unknown) {
    console.error("Страница настроек не открылась:", error);
  }

  override componentDidUpdate(prev: Props) {
    if (prev.page !== this.props.page && this.state.failed) this.setState({ failed: null });
  }

  override render() {
    if (!this.state.failed) return <>{this.props.children}</>;
    return (
      <Result
        status="warning"
        title={i18n.t("podokonnik.page_failed.title")}
        subTitle={i18n.t("podokonnik.page_failed.text")}
        extra={
          <Button type="primary" onClick={() => this.setState({ failed: null })}>
            {i18n.t("podokonnik.page_failed.retry")}
          </Button>
        }
      />
    );
  }
}
