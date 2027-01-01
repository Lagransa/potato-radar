// PR #39 R2 test launcher, outside the upstream source tree. .NET Framework on Windows x64.
// The game exe is only a path selector. The observer samples our own UI process's window geometry.
using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Diagnostics;
using System.Globalization;
using System.Windows.Forms;
using System.Runtime.InteropServices;

internal static class Play39 {
    static readonly string RunDir=AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Ui=Path.Combine(RunDir,"radar-app.exe");
    static readonly string Data=Path.Combine(RunDir,"data");
    static readonly string Reports=Path.GetFullPath(Path.Combine(RunDir,"..","reports"));
    static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
    const string Title="小窗实测  ·  PR #39 R2  ·  v0.1.20";
    const string Ready="READY PR39-R2 msix";
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int l,t,r,b; }
    [StructLayout(LayoutKind.Sequential)] struct MonitorInfo {
        public int size; public Rect bounds,work; public uint flags;
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string text);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window,out Rect rect);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr window,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool GetMonitorInfo(IntPtr monitor,ref MonitorInfo info);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr window);
    // Query by class; only inspect coordinates and state after verifying the PR process ID.
    static IntPtr Owned(int pid,string cls) {
        IntPtr w=IntPtr.Zero;
        for(int i=0;i<64;i++) {
            w=FindWindowEx(IntPtr.Zero,w,cls,null);
            if(w==IntPtr.Zero) break;
            uint owner; GetWindowThreadProcessId(w,out owner);
            if(owner==(uint)pid) return w;
        }
        return IntPtr.Zero;
    }
    static string Measure(int pid) {
        IntPtr main=Owned(pid,"PotatoRadar");
        string state=main==IntPtr.Zero?"unknown":IsIconic(main)?"minimized":IsWindowVisible(main)?"visible":"hidden";
        IntPtr mini=Owned(pid,"PotatoRadarMiniChromeless");
        Rect r;
        if(mini==IntPtr.Zero || !IsWindowVisible(mini) || !GetWindowRect(mini,out r)) return state+",0,,,,,,,,,";
        uint dpi=0;
        try { dpi=GetDpiForWindow(mini); } catch(EntryPointNotFoundException) {}
        var mon=new MonitorInfo { size=Marshal.SizeOf(typeof(MonitorInfo)) };
        string screen=GetMonitorInfo(MonitorFromWindow(mini,2),ref mon)
            ? String.Format(Inv,"{0},{1},{2},{3}",mon.bounds.l,mon.bounds.t,mon.bounds.r,mon.bounds.b) : ",,,";
        return String.Format(Inv,"{0},1,{1},{2},{3},{4},{5},{6}",state,r.l,r.t,r.r-r.l,r.b-r.t,dpi,screen);
    }
    static string Pick(string title,string filter) {
        using(var d=new OpenFileDialog()) {
            d.Title=title; d.Filter=filter; d.CheckFileExists=true;
            d.RestoreDirectory=true; d.Multiselect=false;
            return d.ShowDialog()==DialogResult.OK ? Path.GetFullPath(d.FileName) : null;
        }
    }
    // Same public markers as upstream update.rs. Version and edition checks are NOT proof of origin.
    internal static void CheckVersion(string path,bool msix) {
        bool version=false,store=false;
        const int overlap=96;
        byte[] buf=new byte[131072+overlap];
        using(var f=File.OpenRead(path)) {
            int n,keep=0;
            while((n=f.Read(buf,keep,buf.Length-keep))!=0) {
                int length=keep+n;
                string text=Encoding.ASCII.GetString(buf,0,length);
                if(text.Contains("potato-radar-version=0.1.20;") || text.Contains("potato-radar-version=v0.1.20;")) version=true;
                if(text.Contains("potato-radar-edition=msix;")) store=true;
                keep=Math.Min(overlap,length);
                Buffer.BlockCopy(buf,length-keep,buf,0,keep);
            }
        }
        if(!version || store!=msix)
            throw new Exception(msix?"测试窗口版本或 msix 开关不符，请重新运行 01_Build.cmd。":"请选作者 v0.1.20 的普通便携版 radar-app.exe。不要选旧版、商店版或测试窗口。");
    }
    static void CheckFolder(string path) {
        if(!Directory.Exists(path) || (File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
            throw new Exception("请将整包解压到本机独立文件夹，勿使用链接目录或直接在云盘里运行。");
    }
    // Seed only this kit's private directory, never another installation. Preserve all later UI changes.
    internal static void PrepareData() {
        CheckFolder(RunDir); CheckFolder(Data);
        string file=Path.Combine(Data,"ui.json");
        if(!File.Exists(file)) {
            if(Directory.GetFileSystemEntries(Data).Length>0)
                throw new Exception("测试 data 已有其他文件且缺少配置。请重新解压到空目录。");
            const string initial=@"{""prefs"":{""share_asked"":true,""relay"":false,""stats"":false,""uploads"":[false,false,false,false],""update"":false,""personal"":false,""streamer"":false},""mini"":true,""locked"":false,""personal_on"":true,""seen"":""0.1.20"",""wide"":true,""ape_default_v1"":true,""sink_band_v1"":true,""score_v1"":true,""figs_clicked"":true}";
            using(var f=new FileStream(file,FileMode.CreateNew,FileAccess.Write,FileShare.None))
            using(var w=new StreamWriter(f,new UTF8Encoding(false))) w.Write(initial);
        }
        if((File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0) throw new Exception("测试配置不接受链接文件。");
        // This is a guard for reusing settings saved by the app, not a general JSON deserializer.
        string cfg=Regex.Replace(File.ReadAllText(file),@"\s+","");
        if(!cfg.Contains("\"share_asked\":true") || !cfg.Contains("\"relay\":false") || !cfg.Contains("\"stats\":false") ||
           !cfg.Contains("\"uploads\":[false,false,false,false]") || cfg.Contains("\"stats\":true") || cfg.Contains("\"relay\":true"))
            throw new Exception("当前 data 不是关闭共享和统计的测试配置。请另解压一份，原目录会保留。");
    }
    static string Q(string value) {
        // A root path ends in a backslash, which must survive Windows argument quoting.
        return "\""+value+(value.EndsWith("\\",StringComparison.Ordinal)?"\\":"")+"\"";
    }
    static ProcessStartInfo Program(string path,string args) {
        var si=new ProcessStartInfo(path,args);
        si.WorkingDirectory=RunDir; si.UseShellExecute=false; si.CreateNoWindow=true;
        si.EnvironmentVariables.Remove("RADAR_PORT");
        si.EnvironmentVariables.Remove("RADAR_REPORT_PORT");
        si.EnvironmentVariables.Remove("RADAR_UPDATE_URL");
        return si;
    }
    static void Record(StreamWriter log,Stopwatch elapsed,string backend,string ev,bool alive,string geometry) {
        log.WriteLine(DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff",Inv)+","+elapsed.ElapsedMilliseconds.ToString(Inv)+
            ",PR39-R2,0.1.20,"+backend+","+ev+","+(alive?"1":"0")+","+geometry);
    }
    internal static int Session(string backend,string game,bool official) {
        PrepareData();
        Directory.CreateDirectory(Reports); CheckFolder(Reports);
        var si=Program(backend,"serve --port 0 --data "+Q(Data)+" --game "+Q(game)+" --model full");
        si.RedirectStandardInput=true; si.RedirectStandardOutput=true;
        si.EnvironmentVariables["RADAR_REPORT_PORT"]="1";
        Console.WriteLine("正在启动独立后台。请保留此窗口，结束时先退出雷达主窗口。");
        using(var server=Process.Start(si)) {
            try {
                var first=server.StandardOutput.ReadLineAsync();
                ushort port;
                if(!first.Wait(60000) || !ushort.TryParse(first.Result,NumberStyles.None,Inv,out port) || port==0 || server.HasExited)
                    throw new Exception("未收到有效的本机端口，请核对版本、游戏目录和重复启动情况。");
                // serve reports only its listening port on stdout.
                string csv=Path.Combine(Reports,"mini-"+DateTime.Now.ToString("yyyyMMdd-HHmmss-fff",Inv)+".csv");
                string label=official?"user-selected":"pr39-r2";
                using(var f=new FileStream(csv,FileMode.CreateNew,FileAccess.Write,FileShare.Read))
                using(var log=new StreamWriter(f,new UTF8Encoding(false)))
                using(var app=Process.Start(Program(Ui,port.ToString(Inv)))) {
                    log.AutoFlush=true;
                    log.WriteLine("local_time,elapsed_ms,ui_build,base_version,backend,event,server_alive,main_state,visible,left,top,width,height,window_dpi,monitor_left,monitor_top,monitor_right,monitor_bottom");
                    Console.WriteLine("小窗贴底后最小化主窗。请勿在测试期间开启共享、统计或更新。");
                    Console.WriteLine(official?"原版后台提供旧版设置预览。实战小窗由 PR39-R2 绘制。":"测试后台提供新版设置预览。公开源码可能缺实况数据。");
                    Console.WriteLine("位置记录  "+Path.GetFileName(csv));
                    var elapsed=Stopwatch.StartNew();
                    string prev=null;
                    bool lost=false;
                    while(!app.WaitForExit(200)) {
                        bool quit=!lost && server.HasExited;
                        if(quit) { lost=true; Console.WriteLine("后台已退出，请关闭雷达后重试。"); }
                        string s=Measure(app.Id);
                        if(prev!=s || quit) {
                            Record(log,elapsed,label,quit?"server_exit":"sample",!lost,s);
                            prev=s;
                        }
                    }
                    lost=lost || server.HasExited;
                    Record(log,elapsed,label,app.ExitCode==0?"ui_exit":"ui_error",!lost,"closed,0,,,,,,,,,");
                    if(app.ExitCode!=0 || lost) throw new Exception("本轮窗口或后台异常退出，实测尚未完成。");
                    Console.WriteLine("位置记录已保存。请对照收起前后的 left、top 以及显示器边界。文字、赛果和点击仍需人工确认。");
                }
            } finally {
                try { server.StandardInput.Close(); } catch(IOException) {}
                if(!server.WaitForExit(6000)) Console.WriteLine("后台暂未响应退出，请检查后台状态。");
            }
        }
        return 0;
    }
    [STAThread] static int Main() {
        try {
            Console.OutputEncoding=new UTF8Encoding(false);
            try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch(EntryPointNotFoundException) {}
            Application.EnableVisualStyles();
            if(!File.Exists(Ui) || !Directory.Exists(Data) || File.ReadAllText(Path.Combine(RunDir,"status.txt")).Trim()!=Ready)
                throw new Exception("请先运行 01_Build.cmd。");
            CheckVersion(Ui,true);
            var mode=MessageBox.Show("先退出其他雷达。游戏可停在港口。\n\n是  ·  实战。选择你信任的作者 v0.1.20 普通版作为后台，设置页沿用原版预览。\n\n否  ·  看新设置预览。使用 PR 自带后台，公开源码可能缺实况和赛果。\n\n取消  ·  退出。\n\n两种方式都显示本次 PR 小窗，共用测试包独立的 run\\data。",Title,MessageBoxButtons.YesNoCancel,MessageBoxIcon.Information);
            if(mode==DialogResult.Cancel) return 0;
            bool official=mode==DialogResult.Yes;
            string backend=official?Pick("选择作者 v0.1.20 普通版雷达，请核实来源","雷达程序 (radar-app.exe)|radar-app.exe|应用程序 (*.exe)|*.exe"):Ui;
            if(backend==null) return 0;
            if(official) {
                if(String.Equals(backend,Ui,StringComparison.OrdinalIgnoreCase) ||
                   Path.GetFileName(backend).StartsWith("WorldOfWarships",StringComparison.OrdinalIgnoreCase) ||
                   Path.GetFileName(backend).Equals("Play39.exe",StringComparison.OrdinalIgnoreCase) ||
                   !Path.GetExtension(backend).Equals(".exe",StringComparison.OrdinalIgnoreCase))
                    throw new Exception("请选择作者的雷达程序。");
                CheckVersion(backend,false);
            }
            string exe=Pick("定位游戏根目录里的 WorldOfWarships.exe（仅定位，不启动游戏）","WorldOfWarships.exe|WorldOfWarships.exe");
            if(exe==null) return 0;
            if(!Path.GetFileName(exe).Equals("WorldOfWarships.exe",StringComparison.OrdinalIgnoreCase))
                throw new Exception("请选游戏根目录里的 WorldOfWarships.exe。");
            string game=Path.GetDirectoryName(exe);
            string message="将要启动的后台程序\n"+backend+"\n\n游戏目录\n"+game+
                "\n\n已检查版本标记，请自行核实程序来源。雷达会在本地留存对局，并联网查询船表和战绩。独立测试配置默认关闭共享、上传、统计和更新检查。\n\n记录工具仅记录时间、版本与后台类型、窗口状态、小窗位置与大小、显示器边界及 DPI。是否开始？";
            if(MessageBox.Show(message,Title,MessageBoxButtons.OKCancel,MessageBoxIcon.Information,MessageBoxDefaultButton.Button2)!=DialogResult.OK) return 0;
            return Session(backend,game,official);
        } catch(Exception e) { Console.Error.WriteLine("STOP  "+e.Message); return 1; }
    }
}
