import { Sparkles } from "lucide-react";
import { AiChatPanel } from "../components/AiChatPanel";
import { Badge, PageHeader } from "../components/ui";

export function AiAssistantPage() {
  return (
    <div className="space-y-4">
      <PageHeader
        title="AI Financial Assistant"
        subtitle="Conversational finance analysis & accounting task automation via OpenRouter and live MCP tools"
        badge={
          <Badge variant="brand" dot>
            <Sparkles className="w-3 h-3" /> OpenRouter + Live Books
          </Badge>
        }
      />
      <AiChatPanel mode="page" />
    </div>
  );
}
