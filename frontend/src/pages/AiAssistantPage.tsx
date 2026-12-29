import { Sparkles } from "lucide-react";
import { AiChatPanel } from "../components/AiChatPanel";
import { Badge, PageHeader } from "../components/ui";

export function AiAssistantPage() {
  return (
    <div className="space-y-4">
      <PageHeader
        title="AI Financial Assistant"
        subtitle="Ask questions about your financial position or run authorized accounting tasks conversationally"
        badge={
          <Badge variant="brand" dot>
            <Sparkles className="w-3 h-3" /> Live Financial Copilot
          </Badge>
        }
      />
      <AiChatPanel mode="page" />
    </div>
  );
}
