import ReactMarkdown from "react-markdown";
import gfm from "remark-gfm";
export function Markdown({ text }: { text: string }) {
  return (
    <div className="prose" dir="auto">
      <ReactMarkdown
        remarkPlugins={[gfm]}
        skipHtml
        urlTransform={() => ""}
        components={{
          img: ({ alt }) => (
            <span>[Image blocked{alt ? " · " + alt : ""}]</span>
          ),
          a: ({ children }) => <span className="linktext">{children}</span>,
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}
