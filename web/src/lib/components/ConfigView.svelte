<script lang="ts">
    import {
        OPTIMIZATIONS,
        preset,
        type DebugInfo,
        type Optimization,
        type OptLevel,
    } from "#lib/driver.js";

    interface Props {
        /** What debug information a module carries. */
        debug: DebugInfo;
        /** The preset the optional passes optimize under. */
        opt: OptLevel;
        /** The passes the host turned on in addition to the preset. */
        enable: readonly Optimization[];
        /** The passes the host turned off from the preset. */
        disable: readonly Optimization[];
        /** What to do when another debug information is asked for. */
        onDebug: (debug: DebugInfo) => void;
        /** What to do when another preset is asked for. */
        onOpt: (opt: OptLevel) => void;
        /** What to do when one pass is turned on or off. */
        onPass: (pass: Optimization, enabled: boolean) => void;
    }

    let { debug, opt, enable, disable, onDebug, onOpt, onPass }: Props =
        $props();

    /** Whether the pipeline runs `pass` under the current options. */
    function checked(pass: Optimization): boolean {
        return (
            (preset(opt).includes(pass) || enable.includes(pass)) &&
            !disable.includes(pass)
        );
    }
</script>

<!--
    The configuration of the compiler: what the pipeline is asked for, rather than what it made
    of a buffer. It belongs with the views of the compiler --- the tabs beside this one show
    what it produced --- and it grows with the pipeline: the level is the preset that picks a
    group of passes at once, and a pass beside it is turned on or off alone, so that a host can
    read what that one pass did ([ADR-0042]).

    [adr-0042]: ../../../../docs/adr/0042-optimization-pipeline.md
-->
<section class="part">
    <h2>Debug information</h2>

    <label>
        <select
            data-debug
            value={debug}
            onchange={(it) => onDebug(it.currentTarget.value as DebugInfo)}
        >
            <option value="none">none</option>
            <option value="source-map">source map</option>
            <option value="dwarf-lines">DWARF lines</option>
            <option value="dwarf-full">DWARF full</option>
        </select>
    </label>

    <p class="hint">
        The format of the debug information of a module: the source map of a
        browser, which carries the text of the sources itself; the tables of
        DWARF, which a native debugger reads; or nothing.
    </p>
</section>

<section class="part">
    <h2>Optimization</h2>

    <label>
        <select
            data-opt
            value={opt}
            onchange={(it) => onOpt(it.currentTarget.value as OptLevel)}
        >
            <option value="O0">-O0: none</option>
            <option value="O1">-O1: per-body passes</option>
            <option value="O2">-O2: inlining and Thin-LTO</option>
            <option value="O3">-O3: a larger inlining budget</option>
        </select>
    </label>

    <ul class="passes">
        {#each OPTIMIZATIONS as pass (pass)}
            <li>
                <label>
                    <input
                        type="checkbox"
                        data-pass={pass}
                        checked={checked(pass)}
                        onchange={(it) =>
                            onPass(pass, it.currentTarget.checked)}
                    />
                    {pass}
                </label>
            </li>
        {/each}
    </ul>

    <p class="hint">
        The preset the optional passes run under, and a switch per pass: turning
        one off leaves the rest of the preset where it was, and turning one on
        at -O0 runs that pass alone.
    </p>
</section>

<style>
    .part {
        padding: 0.5rem 0.75rem;
        border-bottom: 1px solid var(--border);
    }

    h2 {
        margin: 0 0 0.35rem;
        color: var(--muted);
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0.06em;
        text-transform: uppercase;
    }

    select {
        width: 100%;
        padding: 0.3rem 0.5rem;
        background: var(--raised);
        border: 1px solid var(--border);
        border-radius: var(--radius);
        color: var(--text);
        font: inherit;
        font-size: 12px;
        cursor: pointer;
    }

    select:hover {
        border-color: #38414f;
    }

    .passes {
        margin: 0.35rem 0 0;
        padding: 0;
        list-style: none;
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 0.15rem 0.5rem;
    }

    .passes label {
        display: flex;
        gap: 0.3rem;
        align-items: center;
        color: var(--text);
        font-size: 11px;
        font-family: var(--mono, monospace);
    }

    .passes input {
        accent-color: var(--accent, #7aa2f7);
    }

    .hint {
        margin: 0.35rem 0 0;
        color: var(--muted);
        font-size: 11px;
    }
</style>
