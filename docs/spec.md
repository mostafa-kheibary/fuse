# Product Vision & Architecture

## Overview "Fuse"

Build a modern, self-hosted, extensible website and application platform designed around three principles:

1. **Everything is customizable.**
2. **Everything is extensible.**
3. **The core never limits what developers can build.**

The platform provides a complete foundation for creating, managing, and operating websites and web applications through a unified administration interface.

It should be approachable for non-technical users who want to manage their website visually, while providing powerful development capabilities for developers who want to build completely custom applications.

The platform is not limited to traditional content management. It must support everything from simple marketing websites and blogs to complex business applications, e-commerce platforms, booking systems, membership platforms, and custom enterprise solutions.

## The Three Main Building Blocks

### 1. Core Platform

The core provides the infrastructure required to operate a website or application.

It is responsible for:

- Authentication and user management
- Roles and permissions
- Content management
- Media management
- Theme installation and management
- Plugin installation and management
- Database infrastructure
- API infrastructure
- Routing
- Server-side rendering
- Static site generation
- Background jobs and scheduling
- Events and hooks
- Administration interface
- Visual customization infrastructure

The core should remain deliberately minimal and application-agnostic.

It provides capabilities rather than enforcing specific application features.

### 2. Plugins — Application Functionality

Plugins are the primary mechanism for extending the platform.

Every plugin is a self-contained application extension written primarily in Lua.

A plugin can introduce entirely new functionality without requiring changes to the core.

Plugins can:

- Create database entities and relationships.
- Define custom business logic.
- Register API endpoints.
- Add custom content types.
- Create administration pages.
- Extend existing administration pages.
- Register custom settings.
- Add dashboard widgets.
- Register frontend components.
- Extend theme functionality.
- Subscribe to system events.
- Execute background jobs.
- Implement workflows.
- Integrate external services.
- Communicate with other plugins through documented interfaces.

Plugins can also provide Svelte components for rich administration and frontend experiences.

The Lua API should be comprehensive enough that developers can implement complete applications without writing Rust.

A plugin should feel like an independent application module with access to controlled platform capabilities.

### 3. Themes — Complete Frontend Experiences

Themes are complete Svelte applications that determine how a website looks and behaves.

They are not restricted to predefined templates.

Developers have full control over:

- Layouts
- Components
- Pages
- Navigation
- Styling
- Responsive behavior
- Dynamic content
- Data presentation
- Frontend interactions
- SEO
- Server-side rendering

Themes are compiled and rendered on the server.

They communicate with the platform through a dedicated, well-defined CMS API that exposes content, media, settings, users, and plugin-provided functionality.

Themes must support dynamic routes and server-side data fetching.

## Visual Website Customization

A central feature is the ability to make any appropriately designed theme visually editable.

Theme developers explicitly expose editable content through a declarative field API.

The platform extracts this metadata during compilation and automatically generates a visual editing interface.

Website administrators can then customize:

- Text
- Images
- Videos
- Colors
- Links
- Navigation
- Repeated sections
- Feature lists
- Content references
- Structured data
- Other theme-defined values

The editor should organize these values into a structured key-value configuration system.

Changes should be reflected in a live preview without requiring source-code modifications.

Theme developers retain complete design freedom while administrators receive a user-friendly editing experience.

## Developer Experience

The platform must prioritize developer experience as much as functionality.

A developer should be able to:

- Create a plugin using a CLI.
- Define its database schema.
- Write business logic in Lua.
- Register API endpoints.
- Create administration interfaces with Svelte.
- Expose functionality to themes.
- Create a complete frontend using Svelte.
- Define visually editable content.
- Test and debug everything locally.
- Package and distribute the plugin.

Provide comprehensive documentation, Lua language-server definitions, generated TypeScript API clients, development tooling, hot reloading, and clear error reporting.

The entire extension system should be designed to be predictable and understandable by AI coding agents.

## User Experience

The administration interface should feel like a unified application management environment.

A website owner should be able to:

1. Install and activate a theme.
2. Install plugins to add functionality.
3. Manage website pages and content.
4. Customize the website visually.
5. Manage users and permissions.
6. Configure installed extensions.
7. Publish changes.
8. Manage the entire website from one interface.

The experience should not require users to understand the underlying Lua runtime, Rust backend, database, or Svelte compilation system.

## Architectural Philosophy

The platform must distinguish between infrastructure and application functionality.

The Rust core provides secure execution, storage, rendering, authentication, and extension infrastructure.

Lua provides extensible backend application logic.

Svelte provides rich frontend and administration interfaces.

Themes define the complete website experience.

Plugins define application capabilities.

The core should never need to understand what an e-commerce platform, CRM, booking system, or LMS is.

Those are applications built on top of the platform using its extension APIs.

**The ultimate objective is to create a platform where the core provides the foundation, plugins provide the functionality, and themes provide the experience — with no artificial limits on what developers can build.**objective

# Extensible Lua + Svelte CMS

## Complete Technical Implementation Specification

**Project type:** Self-hosted, extensible CMS and application platform  
**Backend:** Rust  
**Web framework:** Axum  
**Database:** PostgreSQL  
**Scripting language:** Lua 5.4  
**Frontend framework:** Svelte 5  
**Styling:** Tailwind CSS  
**Rendering:** Server-side rendering (SSR) + static generation  
**Architecture:** Plugin-driven, modular monolith

---

# 1. Project Vision

Build a self-hosted CMS that provides a minimal but powerful core runtime.

The platform consists of three primary systems:

1. **Core CMS:** Authentication, content management, database management, plugin management, theme management, routing, permissions, and rendering infrastructure.
2. **Plugins:** Lua-based extensions that can introduce entirely new functionality, backend services, APIs, database entities, admin interfaces, and frontend functionality.
3. **Themes:** Svelte-based frontend applications that render CMS content and dynamic data using a dedicated CMS integration API.

The core must not contain application-specific functionality that belongs in plugins.

For example, an e-commerce system should be implemented as a collection of plugins, not as a feature built directly into the CMS.

A developer must be able to build:

- E-commerce platforms
- CRM systems
- Booking platforms
- Membership systems
- Learning management systems
- Custom dashboards
- Business management applications

All without modifying the CMS core.

# 2. Technology Stack

## Backend

| Technology    | Responsibility                     |
| ------------- | ---------------------------------- |
| Rust          | Main backend language              |
| Axum          | HTTP server and routing            |
| Tokio         | Async runtime                      |
| Tower         | Middleware and service composition |
| SQLx          | PostgreSQL access                  |
| PostgreSQL    | Primary database                   |
| mlua          | Lua runtime integration            |
| Lua 5.4       | Plugin scripting                   |
| Serde         | Serialization                      |
| tracing       | Logging and diagnostics            |
| OpenTelemetry | Observability                      |

Use Axum because it provides a mature, composable foundation with Tokio and Tower.

## Frontend

| Technology                       | Responsibility                         |
| -------------------------------- | -------------------------------------- |
| Svelte 5                         | Themes and plugin interfaces           |
| SvelteKit-compatible conventions | Component and application organization |
| Tailwind CSS                     | Styling                                |
| TypeScript                       | Theme and plugin UI development        |
| Vite                             | Development and compilation            |
| Svelte compiler                  | SSR and client bundle generation       |

The CMS itself should provide its own Svelte-based administration panel.

## Rendering runtime

Svelte SSR generates JavaScript. Rust cannot directly execute Svelte-generated JavaScript.

Use an embedded V8 runtime through a Rust-compatible runtime layer such as `deno_core`.

This allows the Rust application to manage isolated JavaScript execution environments for compiled Svelte SSR modules.

The rendering architecture must isolate theme and plugin rendering from the main application runtime.

---

# 3. High-Level Architecture

The platform is a modular monolith with isolated extension runtimes.

```text
CMS PLATFORM
│
├── Core Runtime (Rust)
│   ├── HTTP Server (Axum)
│   ├── Authentication
│   ├── Authorization
│   ├── Plugin Manager
│   ├── Theme Manager
│   ├── Content Engine
│   ├── Database Engine
│   ├── Event System
│   ├── Job Scheduler
│   ├── API Registry
│   ├── Routing Engine
│   └── Rendering Engine
│
├── Lua Runtime
│   ├── Plugin Execution
│   ├── Plugin APIs
│   ├── Hooks
│   ├── Custom Routes
│   ├── Custom Entities
│   ├── Database Operations
│   └── Background Jobs
│
├── Svelte SSR Runtime
│   ├── Theme Rendering
│   ├── Plugin Component Rendering
│   └── Admin Component Rendering
│
├── Administration Panel (Svelte)
│
├── PostgreSQL
│
└── Extensions
    ├── Installed Plugins
    └── Installed Themes
```

The core should expose stable APIs to plugins rather than allowing plugins to modify internal Rust implementation details.

# 4. Core CMS Functionality

The core should provide only the foundational functionality.

## 4.1 Authentication

Implement:

- User registration (configurable)
- Login and logout
- Password hashing using Argon2id
- Session management
- Session expiration
- Password reset
- Email verification integration
- User profiles
- Account management
- Role-based access control
- Permission-based authorization

Authentication should be exposed through APIs that plugins can use.

Plugins must be able to register additional permissions and roles.

Example Lua:

```lua
cms.permissions.register({
    name = "products.create",
    description = "Create products"
})

cms.permissions.register({
    name = "products.delete",
    description = "Delete products"
})

cms.roles.grant("administrator", {
    "products.create",
    "products.delete"
})
```

Do not hardcode application-specific roles into the core.

## 4.2 Administration Panel

Build the administration panel using Svelte 5.

The admin panel should provide:

- Dashboard
- User management
- Content management
- Blog management
- Media library
- Theme management
- Visual theme editor
- Plugin management
- Plugin configuration
- Role and permission management
- System settings
- Logs and diagnostics

Plugins must be able to extend the admin panel without modifying its source code.

## 4.3 Content Management

Implement a flexible content management system.

Core content functionality:

- Create, edit, delete, and publish content
- Draft and published states
- Scheduled publishing
- Revisions and history
- Categories
- Tags
- Media attachments
- Custom fields
- SEO metadata
- Slugs
- Content relationships
- Search
- Content querying API

Content types must be extensible.

For example:

```lua
cms.content_types.register({
    name = "article",
    label = "Articles",
    fields = {
        {
            name = "title",
            type = "text",
            required = true
        },
        {
            name = "body",
            type = "richtext"
        },
        {
            name = "cover",
            type = "media"
        }
    }
})
```

The core should automatically generate basic administration interfaces for registered content types.

## 4.4 Blog

Implement the blog as a foundational content module.

Features:

- Articles
- Categories
- Tags
- Authors
- Drafts
- Publishing
- Scheduled publishing
- Article revisions
- SEO metadata
- Public article routes

The blog should use the same content engine as other content types rather than implementing an entirely separate storage system.

## 4.5 Media Library

Provide a unified media system:

- Image uploads
- Video and document uploads
- File metadata
- MIME type validation
- File size limits
- Media URLs
- Image transformations
- File deletion
- Media selection inside content editors

Storage should support local disk initially, with an abstraction for future S3-compatible storage.

---

# 5. Plugin Architecture

Plugins are one of the most important parts of the platform.

A plugin should be capable of introducing almost any application functionality.

A plugin consists of:

- Lua scripts
- Plugin manifest
- Optional Svelte components
- Optional TypeScript source
- Optional assets
- Optional migrations
- Optional documentation
- Optional tests

Lua defines application behavior.

Svelte provides rich user interfaces.

## 5.1 Plugin Structure

Example:

```text
plugins/
└── ecommerce/
    ├── plugin.json
    ├── main.lua
    ├── migrations/
    │   ├── 001_products.sql
    │   └── 002_orders.sql
    ├── src/
    │   ├── admin/
    │   │   ├── Products.svelte
    │   │   └── Orders.svelte
    │   └── storefront/
    │       └── ProductCard.svelte
    ├── assets/
    ├── tests/
    └── README.md
```

## 5.2 Plugin Manifest

Each plugin must have a manifest.

Example:

```json
{
  "id": "ecommerce",
  "name": "E-commerce",
  "version": "1.0.0",
  "description": "Complete e-commerce functionality",
  "main": "main.lua",
  "runtime": {
    "lua": "5.4"
  },
  "dependencies": [],
  "permissions": [
    "database.read",
    "database.write",
    "routes.register",
    "content.register",
    "admin.register",
    "events.subscribe",
    "jobs.register",
    "media.read"
  ],
  "frontend": {
    "components": true,
    "framework": "svelte"
  }
}
```

## 5.3 Plugin Lifecycle

Support these lifecycle events:

```lua
function plugin.install()
end

function plugin.activate()
end

function plugin.deactivate()
end

function plugin.uninstall()
end

function plugin.upgrade(previous_version)
end
```

The platform must distinguish installation, activation, deactivation, and removal.

Deactivating a plugin must not automatically delete its data.

Uninstallation must have an explicit data-retention policy.

## 5.4 Plugin Capabilities

Plugins must be able to:

1. Register custom database entities.
2. Define database migrations.
3. Register custom API routes.
4. Register middleware.
5. Register admin navigation entries.
6. Add admin pages.
7. Add dashboard widgets.
8. Register admin forms and tables.
9. Register custom content types.
10. Register custom fields.
11. Subscribe to system events.
12. Dispatch custom events.
13. Register scheduled jobs.
14. Register background tasks.
15. Add frontend routes.
16. Register Svelte components.
17. Register theme extensions.
18. Add custom settings.
19. Register permissions.
20. Access other plugins through declared APIs.
21. Register custom validation rules.
22. Register custom workflows.

## 5.5 Lua Plugin API

Expose a consistent global `cms` API.

Example:

```lua
cms.routes.get("/api/products", function(ctx)
    local products = cms.db.products.find_many({
        limit = 20
    })

    return ctx.json(products)
end)
```

Register an admin page:

```lua
cms.admin.register_page({
    id = "products",
    title = "Products",
    path = "/products",
    icon = "package",
    component = "ecommerce:Products",
    permission = "products.read"
})
```

Register navigation:

```lua
cms.admin.register_navigation({
    label = "Products",
    icon = "package",
    href = "/products",
    permission = "products.read",
    group = "Commerce"
})
```

Register a setting:

```lua
cms.settings.register({
    key = "ecommerce.currency",
    label = "Default currency",
    type = "select",
    default = "USD",
    options = {
        "USD",
        "EUR",
        "GBP"
    }
})
```

Register an event handler:

```lua
cms.events.on("order.created", function(order)
    -- Custom business logic
end)
```

Register a background job:

```lua
cms.jobs.register({
    id = "expire-pending-orders",
    schedule = "*/10 * * * *",
    handler = function()
        -- Expire pending orders
    end
})
```

All APIs must be documented, typed where applicable, and consistent.

---

# 6. Lua Runtime and Security

Use Lua 5.4 with `mlua` as the initial implementation.

Lua 5.4 is a good balance between stability, portability, and ecosystem maturity.

Plugins execute inside restricted Lua environments.

## 6.1 Sandbox Requirements

The runtime must restrict access to:

- Operating system APIs
- Shell execution
- Arbitrary filesystem access
- Unrestricted network access
- Native library loading
- Debug interfaces
- Unrestricted package loading
- Direct access to Rust internals

Do not expose dangerous Lua standard libraries.

Provide controlled replacements through the `cms` API.

## 6.2 Resource Limits

Implement:

- Instruction-count limits
- Execution timeouts
- Memory limits
- Maximum recursion protection
- Maximum request execution time
- Background job execution limits

A plugin must not be able to exhaust the server's resources.

Use isolated execution contexts and ensure that a plugin failure cannot crash the main application.

For untrusted third-party plugins, prefer process-level isolation in addition to Lua sandboxing. A Lua sandbox alone is not a complete operating-system security boundary.

## 6.3 Async Operations

Rust APIs are asynchronous, while Lua execution is primarily synchronous.

Provide a consistent async bridge for operations such as:

- Database queries
- HTTP requests
- Event publishing
- File operations
- Background jobs

Do not block Tokio worker threads while running long Lua operations.

---

# 7. Database and Custom Entities

PostgreSQL is the primary database.

The core owns its internal tables.

Plugins own their own data structures through namespaced migrations.

Example:

```text
core_users
core_sessions
core_content
core_content_revisions
core_media
core_roles
core_permissions
core_plugins
core_themes

plugin_ecommerce_products
plugin_ecommerce_orders
plugin_ecommerce_order_items
plugin_ecommerce_payments
```

## 7.1 Custom Entities

Plugins must be able to define entities through Lua.

Example:

```lua
cms.entities.register({
    name = "product",
    fields = {
        id = {
            type = "uuid",
            primary = true
        },
        title = {
            type = "string",
            required = true
        },
        price = {
            type = "decimal",
            required = true
        },
        active = {
            type = "boolean",
            default = true
        }
    }
})
```

The core should expose generic database operations:

```lua
cms.db.product.create({
    title = "Keyboard",
    price = 120
})

cms.db.product.find_many({
    where = {
        active = true
    }
})

cms.db.product.update(id, {
    price = 100
})

cms.db.product.delete(id)
```

Important architectural requirement:

Entity registration should produce validated database schemas and migrations. Do not create an unrestricted dynamic SQL engine that silently changes production database schemas.

Use namespaced SQL migrations for complex or performance-sensitive entities.

Provide safe parameterized query APIs.

---

# 8. Theme Architecture

Themes are complete Svelte applications.

A theme controls:

- Public frontend layout
- Page structure
- Navigation
- Header and footer
- Content presentation
- Dynamic pages
- Blog layouts
- SEO presentation
- Responsive design
- Reusable components

Themes must be compiled before production execution.

The Rust application manages compiled artifacts and executes SSR through its embedded JavaScript runtime.

## 8.1 Theme Structure

```text
themes/
└── modern/
    ├── theme.json
    ├── src/
    │   ├── layouts/
    │   │   └── MainLayout.svelte
    │   ├── pages/
    │   │   ├── Home.svelte
    │   │   ├── Blog.svelte
    │   │   └── Article.svelte
    │   ├── components/
    │   │   ├── Header.svelte
    │   │   └── Footer.svelte
    │   └── styles/
    │       └── app.css
    ├── assets/
    └── package.json
```

## 8.2 Theme Data API

Themes should not need to know how PostgreSQL works.

Provide a unified CMS data API.

Example:

```svelte
<script>
  import { cms } from "@cms/theme";

  let articles = cms.content.list("article", {
    limit: 10
  });
</script>

{#each articles as article}
  <article>
    <h2>{article.title}</h2>
    <p>{article.excerpt}</p>
  </article>
{/each}
```

The theme API must support:

- Content queries
- Individual content lookup
- Custom entity queries
- Navigation
- Media
- Site settings
- Current user context
- Plugin-provided data
- Pagination
- Search
- Relationships
- Dynamic routes

All data access must respect the current request's permissions and context.

## 8.3 Dynamic Content

Themes must be able to render content from:

- Core CMS content
- Custom content types
- Plugin entities
- Plugin services
- Dynamic route parameters
- Authenticated user data

For example:

```svelte
<script>
  import { cms } from "@cms/theme";

  let product = cms.plugin("ecommerce")
    .products.getBySlug("mechanical-keyboard");
</script>

<h1>{product.title}</h1>
<p>{product.price}</p>
```

This example illustrates the desired API; the actual implementation must define whether data access is promise-based or uses Svelte-compatible async resource primitives.

## 8.4 SSR

The SSR engine must:

1. Receive an incoming HTTP request.
2. Resolve the active theme.
3. Match the requested route.
4. Load required CMS data.
5. Execute the compiled Svelte SSR component.
6. Render HTML.
7. Inject required metadata and hydration information.
8. Return the final HTTP response.

Support:

- SSR
- Client-side hydration
- Dynamic route parameters
- HTTP status codes
- Redirects
- Head metadata
- Error pages
- Request-scoped data
- Streaming where practical

Use isolated V8 contexts and request-scoped data to prevent cross-request data leakage.

## 8.5 Static Generation

Support optional static generation for pages that can be rendered ahead of time.

For example:

- Homepage
- Blog articles
- Documentation
- Landing pages

Dynamic pages can remain SSR.

Provide cache invalidation when content or plugin data changes.

---

# 9. Visual Theme Editor

The visual theme editor is a major feature.

Its purpose is to allow administrators to edit the content of a Svelte theme without modifying its source code.

The theme developer decides which values are editable.

The CMS discovers those values and generates the corresponding editing interface.

## 9.1 Editable Fields

Provide a theme API that allows developers to mark content as editable.

Example:

```svelte
<script>
  import { cms } from "@cms/theme";

  const title = cms.field("home.hero.title", {
    label: "Hero title",
    type: "text",
    default: "Welcome to our website"
  });

  const description = cms.field("home.hero.description", {
    label: "Hero description",
    type: "textarea"
  });

  const heroImage = cms.field("home.hero.image", {
    label: "Hero image",
    type: "image"
  });
</script>

<section>
  <h1>{title.value}</h1>
  <p>{description.value}</p>
  <img src={heroImage.value} alt="" />
</section>
```

The theme compiler must extract editable-field metadata during compilation.

The runtime should resolve values from the theme's stored configuration.

## 9.2 Field Types

Support:

- Text
- Textarea
- Rich text
- Number
- Boolean
- Color
- Image
- Video
- File
- URL
- Email
- Select
- Multi-select
- Date
- Repeater
- Object
- Content reference
- Dynamic data reference

## 9.3 Repeater Fields

Allow developers to define repeatable content.

Example:

```svelte
<script>
  const features = cms.field("home.features", {
    label: "Features",
    type: "repeater",
    fields: {
      title: {
        type: "text",
        label: "Title"
      },
      description: {
        type: "textarea",
        label: "Description"
      },
      icon: {
        type: "image",
        label: "Icon"
      }
    }
  });
</script>

{#each features.value as feature}
  <div>
    <h3>{feature.title}</h3>
    <p>{feature.description}</p>
  </div>
{/each}
```

## 9.4 Theme Editor UI

The editor should provide:

- Theme page selection
- Editable field navigation
- Grouped settings
- Live preview
- Responsive preview
- Image selection
- Repeater editing
- Save and publish
- Draft configuration
- Revision history

The editor should work from the metadata generated by the theme compiler.

The system must not require administrators to edit Svelte files.

---

# 10. Plugin Frontend Components

Plugins can provide their own Svelte components.

This is required for rich administration interfaces.

For example, an e-commerce plugin might provide:

```text
ecommerce/
└── src/
    └── admin/
        ├── Products.svelte
        ├── ProductEditor.svelte
        ├── Orders.svelte
        └── Analytics.svelte
```

The plugin registers components from Lua:

```lua
cms.ui.register_component({
    id = "Products",
    source = "src/admin/Products.svelte"
})
```

Then registers an admin page:

```lua
cms.admin.register_page({
    id = "products",
    title = "Products",
    path = "/products",
    component = "ecommerce:Products"
})
```

## 10.1 Component Communication

Plugin components must communicate with backend functionality through a generated, typed API client.

Provide:

- Typed request and response schemas
- Authentication context
- Permission checks
- Loading states
- Error handling
- Notifications
- Form helpers
- Data table helpers
- Query caching

Plugin Svelte components must not receive direct access to database connections or arbitrary server internals.

## 10.2 Compilation

Plugin Svelte components must be compiled during installation, development, or build time.

Do not compile Svelte source on every HTTP request.

Provide separate compilation targets for:

- Admin components
- Theme-facing components
- SSR modules
- Browser bundles

The core should resolve component identifiers through a registry.

---

# 11. Plugin and Theme Developer Experience

Developer experience is a first-class requirement.

The platform should be designed to be friendly to both human developers and AI coding agents.

## 11.1 CLI

Provide a CLI called `cms`.

Expected commands:

```bash
cms init

cms dev

cms build

cms start

cms plugin create ecommerce

cms plugin install ./plugins/ecommerce

cms plugin activate ecommerce

cms plugin deactivate ecommerce

cms plugin validate ecommerce

cms plugin test ecommerce

cms theme create modern

cms theme build modern

cms theme activate modern

cms db migrate
```

## 11.2 Development Mode

Development mode should provide:

- Hot reload for Lua plugins
- Svelte HMR for plugin components
- Theme HMR
- Automatic compilation
- Plugin validation
- Error reporting
- Runtime logs
- API inspection
- Theme preview
- Development database migrations

A developer should not need to restart the entire CMS after every plugin modification unless a runtime-level change requires it.

## 11.3 API Documentation

Every Lua API must have:

- Clear documentation
- Usage examples
- Parameter definitions
- Return types
- Error definitions
- Permission requirements

Generate Lua language-server definitions for the `cms` API.

For example:

```text
types/
├── cms.lua
├── cms.db.lua
├── cms.routes.lua
├── cms.events.lua
├── cms.admin.lua
└── cms.content.lua
```

These definitions should enable autocomplete, type hints, and diagnostics in VS Code.

## 11.4 Plugin Templates

Provide official starter templates:

- Basic plugin
- Custom entity plugin
- Admin dashboard plugin
- API plugin
- Content type plugin
- Background worker plugin
- Full-stack plugin with Svelte
- E-commerce example

Provide a complete example e-commerce application as the reference implementation.

---

# 12. Routing and API System

The core owns the main HTTP server.

Plugins can register routes through controlled APIs.

Example:

```lua
cms.routes.register({
    method = "GET",
    path = "/api/products",
    permission = "products.read",
    handler = function(ctx)
        return ctx.json(
            cms.db.product.find_many()
        )
    end
})
```

Support:

- GET
- POST
- PUT
- PATCH
- DELETE
- Route parameters
- Query parameters
- Request body validation
- Authentication middleware
- Permission middleware
- Response serialization
- Error handling

Plugin routes must be namespaced or checked for collisions.

Define route ownership and deterministic registration order.

The system should expose OpenAPI documentation for core and plugin APIs where schemas are available.

---

# 13. Events and Background Jobs

The core should provide an event system.

Plugins must be able to subscribe to core events and events from other plugins when explicitly permitted.

Example:

```lua
cms.events.on("content.published", function(content)
    -- Custom functionality
end)
```

Provide events for:

- User registration
- User login
- Content creation
- Content updates
- Content publishing
- Media uploads
- Plugin activation
- Theme activation

Plugins can define their own events.

## Background Jobs

Support:

- One-time jobs
- Scheduled jobs
- Delayed jobs
- Retry policies
- Failure tracking
- Job logs
- Job cancellation

Use PostgreSQL-backed job persistence initially.

Long-running or CPU-intensive work must run in dedicated workers, not HTTP request handlers.

---

# 14. Permissions and Plugin Isolation

Security must be built into the architecture.

Each plugin declares its required permissions.

The administrator approves permissions during installation or activation.

Examples:

```json
{
  "permissions": [
    "database.read",
    "database.write",
    "routes.register",
    "http.outbound"
  ]
}
```

The core must enforce permissions at runtime, not merely trust the plugin manifest.

Provide:

- User-level permissions
- Role-level permissions
- Plugin-level capabilities
- API-level authorization
- Admin page authorization
- Data ownership checks
- Audit logs

Plugins must not be able to bypass the authorization system by accessing internal database or service objects.

Treat plugin packages as potentially untrusted code.

---

# 15. Installation and Deployment

The platform is self-hosted.

It should be straightforward to install and operate.

Provide:

- Linux support
- Docker support
- Docker Compose
- Environment configuration
- Database initialization
- Database migrations
- Backup and restore
- Health checks
- Structured logging
- Production build
- Reverse proxy compatibility

Example:

```yaml
services:
  cms:
    image: cms:latest
    ports:
      - "3000:3000"
    environment:
      DATABASE_URL: postgres://cms:password@db:5432/cms
    volumes:
      - ./data:/app/data
      - ./plugins:/app/plugins
      - ./themes:/app/themes

  db:
    image: postgres:17
    environment:
      POSTGRES_DB: cms
      POSTGRES_USER: cms
      POSTGRES_PASSWORD: password
    volumes:
      - postgres_data:/var/lib/postgresql/data

volumes:
  postgres_data:
```

The actual production configuration must use secrets rather than example credentials.

---

# 16. Core Database Schema

The initial core schema should include:

| Table                 | Purpose                       |
| --------------------- | ----------------------------- |
| users                 | User accounts                 |
| sessions              | Authentication sessions       |
| roles                 | User roles                    |
| permissions           | Available permissions         |
| role_permissions      | Role permission assignments   |
| user_roles            | User role assignments         |
| content_types         | Registered content types      |
| content               | Content records               |
| content_revisions     | Content history               |
| content_relationships | Content relations             |
| media                 | Uploaded media                |
| settings              | Global settings               |
| theme_settings        | Theme key-value configuration |
| plugins               | Installed plugin registry     |
| plugin_migrations     | Applied plugin migrations     |
| plugin_permissions    | Granted plugin capabilities   |
| jobs                  | Background job records        |
| job_logs              | Job execution history         |
| audit_logs            | Important system activity     |

Plugin-owned tables must use an explicit namespace.

Use UUID identifiers where appropriate, database constraints, indexes, transactions, and proper foreign keys.

---

# 17. Performance and Reliability

Requirements:

- Async HTTP processing
- Connection pooling
- Compiled Lua execution
- Compiled Svelte artifacts
- SSR caching
- Static page generation
- Efficient database queries
- Request-scoped caching
- Background processing
- Bounded runtime resources
- Structured error handling

Do not compile Lua scripts or Svelte components on every request.

The system must support graceful plugin failures.

A broken plugin should not make the entire CMS unavailable.

Provide plugin health information and error isolation.

---

# 18. Testing Strategy

The project must include:

## Rust tests

- Core service tests
- Database integration tests
- Authentication tests
- Permission tests
- Routing tests
- Plugin lifecycle tests
- Runtime sandbox tests

## Lua tests

- Plugin API tests
- Entity tests
- Event tests
- Job tests
- Permission enforcement tests

## Frontend tests

- Theme rendering tests
- SSR tests
- Hydration tests
- Theme editor tests
- Plugin component tests

## End-to-end tests

Test a complete workflow:

1. Install CMS.
2. Create administrator.
3. Install a plugin.
4. Activate the plugin.
5. Register a custom entity.
6. Create records.
7. Register an admin page.
8. Render its Svelte component.
9. Create a theme.
10. Mark theme fields as editable.
11. Edit values in the theme editor.
12. Publish the theme.
13. Request a dynamic frontend route.
14. Verify SSR output.

---

# 19. Implementation Phases

Implementation should happen incrementally.

Do not attempt to build the complete system in one step.

## Phase 1 — Foundation

- Rust project structure
- Axum server
- PostgreSQL connection
- SQLx migrations
- Configuration
- Logging
- Error handling
- Docker Compose

**Deliverable:** Running self-hosted Rust application.

## Phase 2 — Authentication and Admin

- Authentication
- Sessions
- Users
- Roles
- Permissions
- Svelte admin panel
- Admin navigation

**Deliverable:** Functional CMS administration panel.

## Phase 3 — CMS Engine

- Content types
- Content CRUD
- Blog
- Categories
- Tags
- Media library
- Revisions
- Search

**Deliverable:** Working content management system.

## Phase 4 — Lua Runtime

- mlua integration
- Lua 5.4
- Sandboxing
- Resource limits
- `cms` API
- Plugin lifecycle
- Plugin discovery
- Plugin activation

**Deliverable:** Executable Lua plugins.

## Phase 5 — Plugin Extensibility

- Custom entities
- Database migrations
- API routes
- Events
- Background jobs
- Permissions
- Settings
- Admin navigation
- Admin page registration

**Deliverable:** Plugins can introduce complete backend functionality.

## Phase 6 — Svelte Plugin Components

- Component compiler
- Component registry
- V8 SSR runtime
- Admin component rendering
- Typed API generation
- HMR

**Deliverable:** Plugins can provide rich Svelte-based administration interfaces.

## Phase 7 — Theme Engine

- Theme structure
- Svelte compiler integration
- Theme registry
- SSR
- Dynamic routing
- CMS theme API
- Hydration
- Theme activation

**Deliverable:** Functional Svelte themes.

## Phase 8 — Visual Theme Editor

- Editable field extraction
- Field registry
- Key-value storage
- Theme editor UI
- Live preview
- Repeater fields
- Drafts and publishing
- Revision history

**Deliverable:** Fully editable Svelte themes.

## Phase 9 — Static Generation and Optimization

- Static generation
- Page caching
- Cache invalidation
- Asset optimization
- Production builds
- Performance testing

**Deliverable:** Production-ready hybrid rendering system.

## Phase 10 — Developer Experience

- CLI
- Plugin scaffolding
- Theme scaffolding
- Lua type definitions
- Documentation
- Plugin testing tools
- Example plugins
- Complete e-commerce reference implementation

**Deliverable:** A developer platform capable of building entire applications through plugins and themes.

---

# 20. Important Architectural Rules

These rules must be respected throughout implementation.

1. The core must remain application-agnostic.
2. All application-specific functionality belongs in plugins.
3. Plugin backend logic must be written in Lua.
4. Plugin rich interfaces must use Svelte.
5. Themes must be Svelte applications.
6. Themes must access data through the CMS API.
7. Theme-editable values must be discoverable automatically.
8. Svelte components must be compiled ahead of request execution.
9. Lua plugins must execute in restricted environments.
10. Plugin permissions must be enforced by the core.
11. Plugins must have isolated data namespaces.
12. Plugin installation and migration must be versioned.
13. Plugin failures must not crash the core.
14. SSR must be request-isolated.
15. The core must expose stable, documented APIs.
16. The CLI and development experience must be first-class.
17. The architecture must allow developers to build complete applications without modifying Rust core code.

---

# 21. Definition of Done

The project is not considered complete merely because the CMS can publish blog posts.

The actual success criteria are:

- A developer can create a plugin using the CLI.
- The plugin can register custom database entities.
- The plugin can execute arbitrary Lua within its restricted sandbox.
- The plugin can register APIs and backend functionality.
- The plugin can add admin navigation and pages.
- The plugin can render its own Svelte components.
- The plugin can define custom content types.
- The plugin can implement business logic and workflows.
- A developer can create a complete Svelte theme.
- The theme can access dynamic CMS and plugin data.
- The theme can use SSR.
- Developers can mark any appropriate theme content as editable.
- Administrators can edit theme content through the visual editor.
- Static pages can be generated and published.
- Multiple plugins can cooperate through declared APIs and events.
- A complete e-commerce platform can be implemented without changing the CMS core.

**The final product should be a general-purpose application platform with a CMS at its foundation, not simply a CMS that happens to support Lua plugins.**
