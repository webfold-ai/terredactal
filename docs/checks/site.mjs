// Per-site facts the copied checks read. Adapted from webfold-website's
// docs-site checks, which hard-code the website's origin and contract.
export const site = {
  origin: process.env.DOCS_ORIGIN || "https://terredactal.docs.webfold.ai",
  name: "terredactal",
  // The OpenAPI document, relative to this docs root, or null when the product
  // has no HTTP contract.
  openapi: "../openapi.yaml",
  // Where the generated operation pages live, for the page-count check.
  apiRoute: "/api-reference",
  // One deep page a render check opens besides the index.
  deepPage: "/getting-started/quickstart",
};
