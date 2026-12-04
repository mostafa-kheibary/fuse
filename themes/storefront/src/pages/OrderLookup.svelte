<script>
  import Layout from "../components/Layout.svelte";
  import Seo from "../components/Seo.svelte";
  let number = $state("");
  let email = $state("");
  function go(e) {
    e.preventDefault();
    location.href = "/order/" + encodeURIComponent(number.trim()) + "?email=" + encodeURIComponent(email.trim());
  }
</script>

<Seo title="Track your order" noindex />
<Layout>
  <div class="narrow">
    <h1>Track your order</h1>
    <p class="muted">Enter your order number and the email used at checkout.</p>
    <form class="form" onsubmit={go}>
      <label>Order number<input required bind:value={number} placeholder="SH-123456" /></label>
      <label>Email<input required type="email" bind:value={email} /></label>
      <button class="btn primary" type="submit">Find order</button>
    </form>
  </div>
</Layout>
